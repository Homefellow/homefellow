//! Ask on the hub (`[ask]`): a household device leaves a question and picks up the answer later, so it's answered
//! by the household's own model (llama-server, Ollama, a Spark on the LAN) even while the phone is locked or away.
//!
//! The question is answered as Ask on the device answers it, with the same guidance and the same lookups
//! (`homefellow_core::ask::hub`): the model at `[ask] endpoint` is called with every lookup as an OpenAI-compatible
//! function tool, and each tool it calls is run against the household with `Store::lookup` on the hub's own read
//! connection, until it answers. Code gives the model its tools, its guidance and its hard limits — at most
//! `max_steps` model calls, `MAX_CALLS_PER_ROUND` lookups a call and `MAX_LOOKUPS` a question, `timeout_secs` in
//! all — and never reads the question nor changes a word of the answer.
//!
//! A question is bound to the device that signed it: only that device can see it or its answer
//! ([`AskJobs::get`]); any other is told there's no such question. Questions wait their turn for one of `workers`
//! threads, at most [`MAX_WAITING_PER_DEVICE`] at once from one device and `max_jobs` in all (when that many are
//! kept, the one finished longest ago is let go first, so answers nobody has picked up yet can't hold Ask shut for
//! `job_ttl_secs`), and every one (with its answer) is let go `job_ttl_secs` after it was asked. Nothing of a question or an answer is ever logged; the
//! model's API key is never logged nor shown.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use homefellow_core::ask::{MAX_CALLS_PER_ROUND, MAX_LOOKUPS};
use homefellow_core::lookups::LOOKUPS;
use homefellow_core::{HubAskJob, HubAskStatus};
use homefellow_protocol::{DeviceId, FullDate, Moment, RowId};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use zeroize::Zeroizing;

use crate::config::NodeConfig;
use crate::context::HubContext;
use crate::{NodeError, NodeResult};

/// The most questions one device may have waiting or being answered at once.
pub const MAX_WAITING_PER_DEVICE: usize = 4;
/// The longest answer kept, in bytes: a model still writing past it is cut off there.
pub const MAX_ANSWER_BYTES: usize = 32 * 1024;
/// The largest reply read from the model, in bytes.
const MAX_MODEL_REPLY_BYTES: u64 = 8 * 1024 * 1024;
/// What a lookup past the limits is answered with, so the model answers from what it has.
const ENOUGH: &str =
    r#"{"note":"no more lookups for this question; answer from what you have looked up"}"#;

/// What Ask on the hub reports, for the console: never a question, an answer, an address or a key.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskHealth {
    /// The model's name.
    pub model: String,
    /// Questions taken since starting.
    pub asked: u64,
    /// Questions answered.
    pub answered: u64,
    /// Questions that couldn't be.
    pub failed: u64,
    /// Questions waiting or being answered now.
    pub waiting: u64,
}

/// A question as a device left it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The question, as asked.
    pub question: String,
    /// The asking device's today.
    pub today: FullDate,
    /// The chat's earlier (question, answer) turns, oldest first.
    pub history: Vec<(String, String)>,
}

/// Why a question wasn't taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotTaken {
    /// The hub holds as many questions as it keeps.
    Full,
    /// This device has as many waiting as it may.
    DeviceBusy,
}

/// Why a question couldn't be answered: one of Ask's own codes, and words.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Failure {
    code: &'static str,
    message: String,
}

fn failure(code: &'static str, message: impl Into<String>) -> Failure {
    Failure {
        code,
        message: message.into(),
    }
}

struct Job {
    device: DeviceId,
    created_at: Moment,
    finished_at: Option<Moment>,
    status: HubAskStatus,
    answer: Option<String>,
    tools_used: Vec<String>,
    error: Option<Failure>,
    /// The question, until a worker takes it.
    waiting: Option<Question>,
}

impl Job {
    fn view(&self, id: &str) -> HubAskJob {
        HubAskJob {
            job_id: id.to_owned(),
            status: self.status,
            answer: self.answer.clone(),
            tools_used: self.tools_used.clone(),
            error_code: self.error.as_ref().map(|e| e.code.to_owned()),
            error: self.error.as_ref().map(|e| e.message.clone()),
            created_at: Some(self.created_at.to_text()),
            finished_at: self.finished_at.map(|m| m.to_text()),
        }
    }
}

#[derive(Default)]
struct State {
    jobs: HashMap<String, Job>,
    queue: VecDeque<String>,
    stopping: bool,
}

impl State {
    /// Makes room for one more question when `max` are kept: lets go of the one answered (or failed) longest ago.
    /// False when every one kept is still waiting or being answered.
    fn make_room(&mut self, max: usize) -> bool {
        if self.jobs.len() < max {
            return true;
        }
        let oldest = self
            .jobs
            .iter()
            .filter(|(_, j)| j.status != HubAskStatus::Running)
            .min_by(|(a_id, a), (b_id, b)| {
                (a.finished_at, a.created_at, a_id).cmp(&(b.finished_at, b.created_at, b_id))
            })
            .map(|(id, _)| id.clone());
        match oldest {
            Some(id) => {
                self.jobs.remove(&id);
                self.jobs.len() < max
            }
            None => false,
        }
    }
}

struct Settings {
    endpoint: String,
    model: String,
    api_key: Option<Zeroizing<String>>,
    max_steps: usize,
    timeout: Duration,
    ttl_ms: i64,
    max_jobs: usize,
}

/// Ask on the hub: the questions it holds, and the workers answering them.
pub struct AskJobs {
    ctx: Arc<HubContext>,
    settings: Settings,
    state: Mutex<State>,
    wake: Condvar,
    workers: Mutex<Vec<JoinHandle<()>>>,
}

impl std::fmt::Debug for AskJobs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AskJobs")
            .field("model", &self.settings.model)
            .finish_non_exhaustive()
    }
}

fn new_id() -> String {
    let mut raw = [0u8; 16];
    OsRng.fill_bytes(&mut raw);
    hex::encode(raw)
}

/// `text` cut to at most `max` bytes, on a character's edge.
fn cut_bytes(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

impl AskJobs {
    /// Starts Ask on the hub with `[ask]`'s settings: reads the model's API key, if it has one, and starts the
    /// workers.
    pub fn start(cfg: &NodeConfig, ctx: Arc<HubContext>) -> NodeResult<Arc<AskJobs>> {
        let a = &cfg.ask;
        let api_key = match &a.api_key_file {
            Some(p) => Some(crate::config::read_secret(p, "ask.api_key_file")?),
            None => None,
        };
        let jobs = Arc::new(AskJobs {
            ctx: ctx.clone(),
            settings: Settings {
                endpoint: a.endpoint.trim().trim_end_matches('/').to_owned(),
                model: a.model.trim().to_owned(),
                api_key,
                max_steps: a.max_steps.clamp(1, crate::config::MAX_ASK_STEPS),
                timeout: Duration::from_secs(a.timeout_secs),
                ttl_ms: i64::try_from(a.job_ttl_secs.saturating_mul(1000)).unwrap_or(i64::MAX),
                max_jobs: a.max_jobs.max(1),
            },
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
            workers: Mutex::new(Vec::new()),
        });
        let mut workers = Vec::new();
        for n in 0..a.workers.max(1) {
            let me = jobs.clone();
            let handle = std::thread::Builder::new()
                .name(format!("hub-ask-{n}"))
                .spawn(move || me.work())
                .map_err(|e| NodeError::io("starting Ask's workers", e))?;
            workers.push(handle);
        }
        *jobs.workers.lock().unwrap_or_else(|p| p.into_inner()) = workers;
        ctx.health().update(|h| {
            h.connectors.ask = Some(AskHealth {
                model: jobs.settings.model.clone(),
                ..AskHealth::default()
            })
        });
        Ok(jobs)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Lets go of every question asked longer ago than the settings keep them.
    fn purge(&self, state: &mut State) {
        let now = self.ctx.now().as_millis();
        let ttl = self.settings.ttl_ms;
        state
            .jobs
            .retain(|_, j| now.saturating_sub(j.created_at.as_millis()) <= ttl);
        let jobs = &state.jobs;
        state.queue.retain(|id| jobs.contains_key(id));
    }

    fn report(&self, state: &State, change: impl FnOnce(&mut AskHealth)) {
        let waiting = state
            .jobs
            .values()
            .filter(|j| j.status == HubAskStatus::Running)
            .count() as u64;
        self.ctx.health().update(|h| {
            if let Some(a) = h.connectors.ask.as_mut() {
                change(a);
                a.waiting = waiting;
            }
        });
    }

    /// Takes a question from `device`: it waits its turn, and is answered in the background.
    pub fn submit(&self, device: DeviceId, question: Question) -> Result<HubAskJob, NotTaken> {
        let mut state = self.lock();
        self.purge(&mut state);
        if !state.make_room(self.settings.max_jobs) {
            return Err(NotTaken::Full);
        }
        let mine = state
            .jobs
            .values()
            .filter(|j| j.device == device && j.status == HubAskStatus::Running)
            .count();
        if mine >= MAX_WAITING_PER_DEVICE {
            return Err(NotTaken::DeviceBusy);
        }
        let id = new_id();
        let job = Job {
            device,
            created_at: self.ctx.now(),
            finished_at: None,
            status: HubAskStatus::Running,
            answer: None,
            tools_used: Vec::new(),
            error: None,
            waiting: Some(question),
        };
        let view = job.view(&id);
        state.jobs.insert(id.clone(), job);
        state.queue.push_back(id);
        self.report(&state, |a| a.asked += 1);
        drop(state);
        self.wake.notify_one();
        Ok(view)
    }

    /// A question `device` asked, as it stands; `None` for one it didn't ask (another device's, let go, or never
    /// asked), so nobody learns of another's.
    pub fn get(&self, device: &DeviceId, id: &str) -> Option<HubAskJob> {
        let mut state = self.lock();
        self.purge(&mut state);
        state
            .jobs
            .get(id)
            .filter(|j| &j.device == device)
            .map(|j| j.view(id))
    }

    /// Every question `device` asked that's still kept, newest first.
    pub fn list(&self, device: &DeviceId) -> Vec<HubAskJob> {
        let mut state = self.lock();
        self.purge(&mut state);
        let mut mine: Vec<(Moment, HubAskJob)> = state
            .jobs
            .iter()
            .filter(|(_, j)| &j.device == device)
            .map(|(id, j)| (j.created_at, j.view(id)))
            .collect();
        mine.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.job_id.cmp(&b.1.job_id)));
        mine.into_iter().map(|(_, j)| j).collect()
    }

    /// Stops the workers: each stops once the question it's on is answered (never waited for here, so stopping
    /// the hub never waits on a slow model); questions still waiting are never answered.
    pub fn stop(&self) {
        self.lock().stopping = true;
        self.wake.notify_all();
        self.workers
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clear();
    }

    /// One worker: takes the next question, answers it, keeps the answer.
    fn work(&self) {
        loop {
            let (id, device, question) = {
                let mut state = self.lock();
                loop {
                    if state.stopping {
                        return;
                    }
                    let next = state.queue.pop_front();
                    match next {
                        Some(id) => {
                            let taken = state.jobs.get_mut(&id).and_then(|j| {
                                let q = j.waiting.take()?;
                                Some((j.device, q))
                            });
                            if let Some((device, q)) = taken {
                                break (id, device, q);
                            }
                        }
                        None => {
                            state = self.wake.wait(state).unwrap_or_else(|p| p.into_inner());
                        }
                    }
                }
            };
            let result = self.answer(&device, &question);
            let mut state = self.lock();
            let now = self.ctx.now();
            if let Some(job) = state.jobs.get_mut(&id) {
                job.finished_at = Some(now);
                match result {
                    Ok((answer, tools)) => {
                        job.status = HubAskStatus::Done;
                        job.answer = Some(answer);
                        job.tools_used = tools;
                    }
                    Err((f, tools)) => {
                        log_line!("warn", "Ask on the hub: a question failed: {}", f.code);
                        job.status = HubAskStatus::Failed;
                        job.error = Some(f);
                        job.tools_used = tools;
                    }
                }
                let done = job.status == HubAskStatus::Done;
                self.report(&state, |a| {
                    if done {
                        a.answered += 1;
                    } else {
                        a.failed += 1;
                    }
                });
            }
        }
    }

    /// Answers one question: model calls, each tool it calls run as a lookup, until it answers. The lookups that
    /// ran are said either way.
    #[allow(clippy::type_complexity)]
    fn answer(
        &self,
        device: &DeviceId,
        q: &Question,
    ) -> Result<(String, Vec<String>), (Failure, Vec<String>)> {
        let mut used = Vec::new();
        match self.answer_into(device, q, &mut used) {
            Ok(a) => Ok((a, used)),
            Err(f) => Err((f, used)),
        }
    }

    fn answer_into(
        &self,
        device: &DeviceId,
        q: &Question,
        used: &mut Vec<String>,
    ) -> Result<String, Failure> {
        let started = Instant::now();
        let asking = RowId::from_bytes(*device.as_bytes());
        let guidance = self
            .ctx
            .read(|s| {
                homefellow_core::ask::hub::guidance(s, q.today, &asking)
                    .map_err(|e| NodeError::Sync(e.into()))
            })
            .map_err(|e| failure("ask_core", e.to_string()))?;
        let mut messages = vec![
            json!({ "role": "system", "content": guidance }),
            json!({
                "role": "user",
                "content": homefellow_core::ask::hub::question(&q.question, &q.history),
            }),
        ];
        let tools = homefellow_core::ask::hub::tools();
        let mut lookups = 0usize;
        for step in 0..self.settings.max_steps {
            let last = step + 1 == self.settings.max_steps;
            let left = self.settings.timeout.saturating_sub(started.elapsed());
            if left.is_zero() {
                return Err(failure(
                    "ask_too_slow",
                    "the model took longer than a question may",
                ));
            }
            let body = json!({
                "model": self.settings.model,
                "messages": messages,
                "tools": tools,
                "tool_choice": if last { "none" } else { "auto" },
                "stream": false,
            });
            let reply = self.call(left, &body)?;
            let message = reply
                .pointer("/choices/0/message")
                .filter(|m| m.is_object())
                .ok_or_else(|| failure("ask_model_failed", "the model's reply had no message"))?;
            let calls: Vec<Json> = message
                .get("tool_calls")
                .and_then(Json::as_array)
                .cloned()
                .unwrap_or_default();
            if !calls.is_empty() && !last {
                messages.push(json!({
                    "role": "assistant",
                    "content": message.get("content").cloned().unwrap_or(Json::Null),
                    "tool_calls": calls,
                }));
                for (i, call) in calls.iter().enumerate() {
                    let id = call
                        .get("id")
                        .and_then(Json::as_str)
                        .map(str::to_owned)
                        .unwrap_or_else(|| format!("call_{step}_{i}"));
                    let name = call
                        .pointer("/function/name")
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let content = if i >= MAX_CALLS_PER_ROUND || lookups >= MAX_LOOKUPS {
                        ENOUGH.to_owned()
                    } else {
                        lookups += 1;
                        let args = match call.pointer("/function/arguments") {
                            Some(Json::String(s)) => {
                                serde_json::from_str(s).unwrap_or_else(|_| Json::String(s.clone()))
                            }
                            Some(v) => v.clone(),
                            None => json!({}),
                        };
                        let answer = self
                            .ctx
                            .read(|s| {
                                s.lookup(&name, &args, q.today, &s.calendar_events())
                                    .map_err(|e| NodeError::Sync(e.into()))
                            })
                            .map_err(|e| failure("ask_core", e.to_string()))?;
                        if LOOKUPS.iter().any(|l| l.name == name) && !used.contains(&name) {
                            used.push(name.clone());
                        }
                        answer.to_text()
                    };
                    messages.push(json!({
                        "role": "tool",
                        "tool_call_id": id,
                        "name": name,
                        "content": content,
                    }));
                }
                continue;
            }
            let text = message
                .get("content")
                .and_then(Json::as_str)
                .unwrap_or_default();
            if text.trim().is_empty() {
                return Err(failure(
                    "ask_model_failed",
                    if calls.is_empty() {
                        "the model gave no answer".to_owned()
                    } else {
                        format!(
                            "the model was still looking things up after {} calls",
                            self.settings.max_steps
                        )
                    },
                ));
            }
            return Ok(cut_bytes(text, MAX_ANSWER_BYTES));
        }
        Err(failure(
            "ask_model_failed",
            format!(
                "the model was still looking things up after {} calls",
                self.settings.max_steps
            ),
        ))
    }

    /// One call to the model's chat completions, with `left` to answer.
    fn call(&self, left: Duration, body: &Json) -> Result<Json, Failure> {
        let agent = crate::http::client(left, false);
        let url = format!("{}/chat/completions", self.settings.endpoint);
        let mut headers = vec![("Content-Type", "application/json".to_owned())];
        if let Some(k) = &self.settings.api_key {
            headers.push(("Authorization", format!("Bearer {}", k.as_str())));
        }
        let bytes = serde_json::to_vec(body).map_err(|e| failure("ask_core", e.to_string()))?;
        let fetched = crate::http::fetch(
            &agent,
            "POST",
            &url,
            &headers,
            Some(bytes),
            MAX_MODEL_REPLY_BYTES,
        )
        .map_err(|e| {
            if e.contains("in time") {
                failure("ask_too_slow", "the model didn't answer in time")
            } else {
                failure(
                    "ask_unreachable",
                    format!("the model couldn't be reached: {e}"),
                )
            }
        })?;
        if !(200..300).contains(&fetched.status) {
            return Err(failure(
                "ask_model_failed",
                format!("the model's address answered {}", fetched.status),
            ));
        }
        serde_json::from_slice(&fetched.body)
            .map_err(|_| failure("ask_model_failed", "the model's reply doesn't read"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(device: u8, created: i64, status: HubAskStatus, finished: Option<i64>) -> Job {
        Job {
            device: DeviceId::from_bytes([device; 16]),
            created_at: Moment::from_millis(created).unwrap(),
            finished_at: finished.map(|f| Moment::from_millis(f).unwrap()),
            status,
            answer: None,
            tools_used: Vec::new(),
            error: None,
            waiting: None,
        }
    }

    #[test]
    fn a_full_hub_lets_the_answer_finished_longest_ago_go_before_refusing() {
        let mut state = State::default();
        let base = 1_800_000_000_000;
        state.jobs.insert(
            "done-late".into(),
            job(1, base, HubAskStatus::Done, Some(base + 9_000)),
        );
        state.jobs.insert(
            "failed-early".into(),
            job(1, base + 1_000, HubAskStatus::Failed, Some(base + 2_000)),
        );
        state.jobs.insert(
            "asking".into(),
            job(2, base + 3_000, HubAskStatus::Running, None),
        );
        // Room already: nothing goes.
        assert!(state.make_room(4));
        assert_eq!(state.jobs.len(), 3);
        // Full: the one finished longest ago goes, whoever asked it; a question still being answered never does.
        assert!(state.make_room(3));
        assert!(!state.jobs.contains_key("failed-early"));
        assert!(state.make_room(2));
        assert!(!state.jobs.contains_key("done-late"));
        assert!(!state.make_room(1), "only one still being answered: full");
        assert!(state.jobs.contains_key("asking"));
    }

    #[test]
    fn an_answer_is_cut_on_a_characters_edge_only_past_the_limit() {
        assert_eq!(cut_bytes("Saturday", 100), "Saturday");
        assert_eq!(cut_bytes("café", 4), "caf");
        assert_eq!(new_id().len(), 32);
        assert_ne!(new_id(), new_id());
    }
}
