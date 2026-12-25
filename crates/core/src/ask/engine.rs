//! Our own step-by-step `ask`, on the library's state machine. The app calls [`Asker::step`] again and again;
//! each call does one thing and returns at once:
//!
//! 1. a model call running in the background: report what it has written so far, or take what it produced;
//! 2. lookups the model asked for: run them now, on the caller's thread, and add their answers;
//! 3. an answer: record it in the chat and end the turn;
//! 4. otherwise: start the next model call in the background.
//!
//! The turn's conversation is saved after every change, so a turn survives the app being suspended or closed:
//! opening it again carries on from the last saved point. Nothing can say "working" for ever: each model call has
//! a deadline, each turn has one, the model calls are counted here (not by the library), and what a model writes
//! is capped, the call cut off there.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use oi_kit_agent::events::AgentEvent;
use oi_kit_agent::inference::{InferenceEffect, InferenceRunner};
use oi_kit_agent::machine::{MachineSession, StateMachine, Step};
use oi_kit_agent::operation::{ends_turn, Emitter, MachineEffect, Operation, RunStatus};
use oi_kit_agent::tool_call_state::pending_tool_requests;
use oi_kit_providers::base::{MessageStream, Provider};
use oi_kit_providers::conversation::message::{Message, MessageContent};
use oi_kit_providers::conversation::token_usage::ProviderUsage;
use oi_kit_providers::conversation::Conversation;
use oi_kit_providers::errors::ProviderError;
use oi_kit_providers::model::ModelConfig;
use rmcp::model::{Role, Tool};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use tokio_util::sync::CancellationToken;

use homefellow_protocol::{FullDate, RowId};

use super::chat::{checked_question, ChatLine, Ending, Speaker, TurnCache};
use super::guidance::{self, Context};
use super::model::Model;
use super::proposals;
use super::setting::ModelSetting;
use super::telemetry;
use super::tools;
use super::turn::{TurnTools, WriteCall, WriteReply};
use super::AskError;
use super::{Progress, MAX_CALLS_PER_ROUND, MAX_LOOKUPS, MAX_MODEL_CALLS, MAX_PARTIAL};
use crate::store::Store;

/// The library's version, written with each cached turn; a cache from another version is thrown away.
const LIBRARY: &str = "oi-kit 0.1.0-alpha.15";
/// Kept free for the answer, in bytes: about the 1,024 tokens an answer may take.
const ANSWER_BYTES: usize = 4_096;
/// How long a test of a model may take.
const TEST_TIMEOUT: Duration = Duration::from_secs(20);
/// How many tests of a model are kept waiting to be collected; older ones are forgotten.
const MAX_TESTS: usize = 8;
/// Added to the guidance for the one more call after an answer ran too long.
/// Said to a model whose answer looked nothing up, once, as the conversation's next line (the guidance stays the
/// same, so what was read before is kept).
const LOOK_FIRST: &str = "\nYour last answer didn't look anything up. Look it up with the tools first, then answer only from what they return.";
/// Whether an answer that looked nothing up is sent back once; for measuring until chosen.
pub(super) static LOOK_FIRST_NUDGE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

const FIRMER: &str = "\nYour last reply ran too long. Look up what you need with the tools, then answer in one or two short sentences, without repeating yourself.";
const EMPTY_RETRY: &str = "Your last reply had no visible answer or tool call. Call the lookup or write tool you need, or give your concise final answer now.";
const FINAL_STEP: &str = "\nThis is your last step for this question. Do not call any more tools — give your concise final answer now from what you already have.";

/// How long things may take. The defaults suit a phone; tests shorten them.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// The longest one model call may take, if the model doesn't say otherwise.
    pub call: Option<Duration>,
    /// The longest a question may take from its first model call, in this run of the app.
    pub turn: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            call: None,
            turn: Duration::from_secs(10 * 60),
        }
    }
}

/// Our own state for a turn, kept with its conversation.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct TurnState {
    // Preserve the original cache keys for interrupted turns.
    #[serde(flatten)]
    tools: TurnTools,
    /// The model calls made so far, counted here.
    calls: usize,
    /// Whether the one retry after an answer ran too long has been used.
    retried: bool,
    /// Whether an answer that looked nothing up was sent back once to look it up first.
    #[serde(default)]
    nudged: bool,
    /// Whether the lookups the model asked for have been reported as under way (they run on the next step).
    #[serde(default)]
    announced: bool,
    /// The next id given to a lookup the model asks for.
    next_id: u32,
    /// A question can be asked twice using exactly the same words.
    question_id: String,
    /// Each lookup run this turn, with its arguments, to answer a repeat with a note.
    #[serde(default)]
    asked: Vec<String>,
    /// Whether the latest model call was sent a shortened conversation: a lookup asked for again then runs again.
    #[serde(default)]
    shortened: bool,
}

/// How long one model call took and how much it carried, for measuring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CallStat {
    /// Milliseconds from asking to the last word.
    pub millis: u64,
    /// The guidance's size, in bytes.
    pub prompt_bytes: usize,
    /// The conversation's size, in bytes.
    pub turn_bytes: usize,
    /// Tokens read, as the model said.
    pub input_tokens: Option<i64>,
    /// Tokens written, as the model said.
    pub output_tokens: Option<i64>,
}

/// One assistant function call captured in canonical OpenAI function-calling format (bench/training only).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraceFunctionCall {
    pub name: String,
    pub arguments: Json,
}

/// One assistant tool call entry (`{"id", "type": "function", "function": {...}}`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraceToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub function: TraceFunctionCall,
}

/// One canonical chat message captured from a real Ask turn (`user`, `assistant`, or `tool`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraceMessage {
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// Full teacher reasoning/thinking trace preserved verbatim (from `Thinking` blocks or inline `<think>`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<TraceToolCall>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Canonical multi-step trace captured from one completed Ask turn (opt-in for `hf-bench --export-traces`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapturedTrace {
    pub system: String,
    pub tools: Vec<Json>,
    pub messages: Vec<TraceMessage>,
    pub final_answer: String,
    pub ending: String,
    pub small_guidance: bool,
    pub read_only_device: bool,
}

#[derive(Debug, Clone)]
struct TraceMeta {
    system: String,
    tools: Vec<Json>,
    small_guidance: bool,
    read_only_device: bool,
}

/// The library's session: the turn's conversation, loaded fresh for each model call.
#[derive(Clone)]
struct Turn {
    conversation: Conversation,
}

impl MachineSession for Turn {
    fn id(&self) -> &str {
        "ask"
    }
    fn conversation(&self) -> Option<&Conversation> {
        Some(&self.conversation)
    }
}

/// What a step produced: a message, or what the provider said about the call (tokens, why it stopped).
enum Effect {
    Message(Box<Message>),
    Usage(Box<ProviderUsage>),
}

impl From<Message> for Effect {
    fn from(m: Message) -> Self {
        Effect::Message(Box::new(m))
    }
}

impl MachineEffect for Effect {
    fn ensure_message_ids(&mut self) {
        if let Effect::Message(m) = self {
            if m.id.is_none() {
                m.id = Some(format!("msg_{}", RowId::random().to_text()));
            }
        }
    }
}

impl InferenceEffect for Effect {
    fn record_usage(usage: ProviderUsage) -> Self {
        Effect::Usage(Box::new(usage))
    }
}

/// The guidance and the lookups, given to every model call.
struct Guide {
    prompt: String,
    tools: Vec<Tool>,
}

#[async_trait]
impl Operation<Turn, Effect> for Guide {
    fn name(&self) -> &'static str {
        "homefellow_guide"
    }
    async fn inference_tools(&self, _session: &Turn) -> anyhow::Result<Vec<Tool>> {
        Ok(self.tools.clone())
    }
    async fn prompt_parts(
        &self,
        _session: &Turn,
        _conversation: &Conversation,
    ) -> anyhow::Result<Vec<(String, String)>> {
        Ok(vec![("homefellow".into(), self.prompt.clone())])
    }
}

/// The model's provider, watched: the library turns a failed call into an English message in the conversation,
/// so the failure itself is kept here to be told apart by kind.
struct Watched {
    inner: Arc<dyn Provider>,
    failure: Arc<Mutex<Option<ProviderError>>>,
}

#[async_trait]
impl Provider for Watched {
    fn get_name(&self) -> &str {
        self.inner.get_name()
    }

    async fn stream(
        &self,
        config: &ModelConfig,
        system: &str,
        messages: &[Message],
        tools: &[Tool],
    ) -> Result<MessageStream, ProviderError> {
        use futures::StreamExt;
        let failure = self.failure.clone();
        let keep = move |e: &ProviderError| {
            *failure.lock().unwrap_or_else(PoisonError::into_inner) = Some(clone_error(e));
        };
        match self.inner.stream(config, system, messages, tools).await {
            Err(e) => {
                keep(&e);
                Err(e)
            }
            Ok(stream) => Ok(Box::pin(stream.inspect(move |item| {
                if let Err(e) = item {
                    keep(e);
                }
            }))),
        }
    }
}

/// Enough of an error to tell its kind (the library's errors aren't `Clone`).
fn clone_error(e: &ProviderError) -> ProviderError {
    match e {
        ProviderError::NetworkError(s) => ProviderError::NetworkError(s.clone()),
        ProviderError::EndpointNotFound(s) => ProviderError::EndpointNotFound(s.clone()),
        ProviderError::RequestFailed(s) => ProviderError::RequestFailed(s.clone()),
        ProviderError::ServerError(s) => ProviderError::ServerError(s.clone()),
        other => ProviderError::ExecutionError(other.to_string()),
    }
}

/// What one model call produced.
struct Called {
    messages: Vec<Message>,
    /// It ran to the most an answer may take, or was cut off for writing on and on.
    cut_off: bool,
    input_tokens: Option<i64>,
    output_tokens: Option<i64>,
    /// Filled in by the caller: how long it took, and what was sent.
    millis: u64,
    prompt_bytes: usize,
    turn_bytes: usize,
}

/// A model call in the background.
struct Running {
    question_id: String,
    cancel: CancellationToken,
    shared: Arc<Mutex<Shared>>,
    /// What's measured about it for the log: the model, whether it runs on the device, when it started.
    model: String,
    on_device: bool,
    file_bytes: Option<u64>,
    started: Instant,
}

#[derive(Default)]
struct Shared {
    partial: String,
    outcome: Option<Result<Called, AskError>>,
}

/// A test of a model in the background.
type TestSlot = Arc<Mutex<Option<Result<Duration, AskError>>>>;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs asks. One per open device; it holds the model calls running in the background, by chat, and the tests of
/// a model, by id.
pub struct Asker {
    runtime: Mutex<Option<Arc<tokio::runtime::Runtime>>>,
    running: Mutex<HashMap<String, Running>>,
    /// When each turn's first model call started in this run of the app.
    started: Mutex<HashMap<String, Instant>>,
    tests: Mutex<Vec<(String, TestSlot)>>,
    /// Each chat's model calls in its latest question, for measuring.
    stats: Mutex<HashMap<String, Vec<CallStat>>>,
    /// Each chat's model calls in its latest question, as logged, for the line under the answer.
    logged: Mutex<HashMap<String, Vec<telemetry::CallLog>>>,
    /// Where the log is kept (the folder above the models), once the app has said.
    log_folder: Mutex<Option<std::path::PathBuf>>,
    /// The speed check, when one runs.
    speed: super::speed::Shared,
    /// The warm-up running, if one is: its cancel, and whether it has finished.
    warming: Mutex<Option<(CancellationToken, Arc<std::sync::atomic::AtomicBool>)>>,
    /// Only for standalone benchmark databases without a device person.
    fixture_actor: Option<RowId>,
    /// Opt-in bench-only trace capture (always false in production app builds).
    capture_trace: std::sync::atomic::AtomicBool,
    trace_meta: Mutex<HashMap<String, TraceMeta>>,
    traces: Mutex<HashMap<String, CapturedTrace>>,
    limits: Limits,
}

impl Default for Asker {
    fn default() -> Self {
        Asker::new()
    }
}

impl std::fmt::Debug for Asker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Asker")
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

impl Asker {
    /// An asker with nothing running.
    pub fn new() -> Asker {
        Asker::with_limits(Limits::default())
    }

    /// An asker with its own deadlines.
    pub fn with_limits(limits: Limits) -> Asker {
        Asker {
            runtime: Mutex::new(None),
            running: Mutex::new(HashMap::new()),
            started: Mutex::new(HashMap::new()),
            tests: Mutex::new(Vec::new()),
            stats: Mutex::new(HashMap::new()),
            logged: Mutex::new(HashMap::new()),
            log_folder: Mutex::new(None),
            speed: Arc::default(),
            warming: Mutex::new(None),
            fixture_actor: None,
            capture_trace: std::sync::atomic::AtomicBool::new(false),
            trace_meta: Mutex::new(HashMap::new()),
            traces: Mutex::new(HashMap::new()),
            limits,
        }
    }

    fn runtime(&self) -> Result<Arc<tokio::runtime::Runtime>, AskError> {
        let mut rt = lock(&self.runtime);
        if let Some(r) = rt.as_ref() {
            return Ok(r.clone());
        }
        let r = Arc::new(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name("homefellow-ask")
                .enable_all()
                .build()
                .map_err(|_| AskError::ModelBroken)?,
        );
        *rt = Some(r.clone());
        Ok(r)
    }

    /// Asks a question in a chat, or in a new one. A question still waiting in that chat is stopped first, and
    /// recorded as stopped. Returns the chat.
    pub fn begin_question(
        &self,
        store: &mut Store,
        chat: Option<&RowId>,
        question: &str,
    ) -> Result<(RowId, String), AskError> {
        let question = checked_question(question)?;
        crate::edit_group(store, |store| self.begin(store, chat, question))
    }

    fn begin(
        &self,
        store: &mut Store,
        chat: Option<&RowId>,
        question: String,
    ) -> Result<(RowId, String), AskError> {
        let chat = match chat {
            Some(c) => {
                if store.open_question(c)?.is_some() {
                    self.stop_current(store, c)?;
                }
                c.clone()
            }
            None => store.new_chat(&question)?,
        };
        store.clear_turn_cache(&chat)?;
        let turn = store.add_line(&chat, Speaker::Person, &question, None)?.id;
        lock(&self.stats).remove(&chat.to_text());
        lock(&self.logged).remove(&chat.to_text());
        if self
            .capture_trace
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            lock(&self.trace_meta).remove(&chat.to_text());
            lock(&self.traces).remove(&chat.to_text());
        }
        Ok((chat, turn))
    }

    /// The model calls a chat's latest question made: how long each took and what it carried.
    pub fn call_stats(&self, chat: &RowId) -> Vec<CallStat> {
        lock(&self.stats)
            .get(&chat.to_text())
            .cloned()
            .unwrap_or_default()
    }

    fn record(&self, key: &str, stat: CallStat) {
        let mut stats = lock(&self.stats);
        if stats.len() > 200 && !stats.contains_key(key) {
            stats.clear();
        }
        stats.entry(key.to_owned()).or_default().push(stat);
    }

    /// Whether a model call is running for a chat. A chat with a question waiting and nothing running was
    /// stopped when the app closed.
    pub fn is_working(&self, chat: &RowId) -> bool {
        lock(&self.running).contains_key(&chat.to_text())
    }

    /// Cancel the active call before keeping the stopped line.
    pub(super) fn stop_current(
        &self,
        store: &mut Store,
        chat: &RowId,
    ) -> Result<Option<ChatLine>, AskError> {
        let active = store.ask_turn(chat)?;
        let key = chat.to_text();
        let running = lock(&self.running).remove(&key);
        lock(&self.started).remove(&key);
        let partial = running.and_then(|r| {
            r.cancel.cancel();
            (Some(&r.question_id) == active.as_ref()).then(|| spoken(&lock(&r.shared).partial))
        });
        if active.is_none() || store.open_question(chat)?.is_none() {
            return Ok(None);
        }
        let mut state = load_state(store, chat)?;
        // Stopping cancels unfinished drafts. Already saved additions still need their Undo cards.
        state.tools.proposals = store.applied_cards(chat)?;
        Ok(Some(store.finish_turn_full(
            chat,
            &partial.unwrap_or_default(),
            &state.tools.looked_up,
            &state.tools.proposals,
            Ending::Stopped,
            None,
        )?))
    }

    /// One step of the question waiting in a chat, with the model chosen on this device. `models` is the folder
    /// the app keeps model files in; `today` is the household's today.
    pub fn step_for(
        &self,
        store: &mut Store,
        chat: &RowId,
        today: FullDate,
        setting: &ModelSetting,
        models: Option<&Path>,
        expected: Option<&RowId>,
    ) -> Result<Progress, AskError> {
        // A step that only reports a running call needs no model; one that would start a call does.
        if let Some(folder) = models.and_then(Path::parent) {
            *lock(&self.log_folder) = Some(folder.to_path_buf());
        }
        let model = setting.model(models);
        crate::edit_group(store, |store| {
            store.check_question(chat, expected)?;
            self.advance(store, chat, today, move || model)
        })
    }

    /// Ends a turn, forgetting when it started; with where its time went beside the answer.
    fn finish(
        &self,
        store: &mut Store,
        chat: &RowId,
        text: &str,
        state: &TurnState,
        conversation: &Conversation,
        ending: Ending,
    ) -> Result<Progress, AskError> {
        let key = chat.to_text();
        lock(&self.started).remove(&key);
        let ending_word = serde_json::to_value(ending)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        if self
            .capture_trace
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            if let Some(meta) = lock(&self.trace_meta).remove(&key) {
                let trace = CapturedTrace {
                    system: meta.system,
                    tools: meta.tools,
                    messages: build_trace_messages(conversation),
                    final_answer: text.to_owned(),
                    ending: ending_word.clone(),
                    small_guidance: meta.small_guidance,
                    read_only_device: meta.read_only_device,
                };
                lock(&self.traces).insert(key.clone(), trace);
            }
        }
        // The question's line in the log: counts only.
        if let Some(folder) = self.log_folder() {
            telemetry::question(
                &folder,
                &key,
                &telemetry::QuestionLog {
                    calls: state.calls,
                    lookups: state.asked.len(),
                    hit_limit: state.retried,
                    repeated_lines_dropped: 0,
                    ending: ending_word,
                },
            );
        }
        let timings =
            telemetry::summary(lock(&self.logged).get(&key).map_or(&[][..], Vec::as_slice));
        Ok(Progress::Done(store.finish_turn_full(
            chat,
            text,
            &state.tools.looked_up,
            &state.tools.proposals,
            ending,
            Some(&timings),
        )?))
    }

    /// The speed check's state, shared with its thread.
    pub fn speed_check(&self) -> super::speed::Shared {
        self.speed.clone()
    }

    /// The speed check: (running, questions done, questions in all).
    pub fn speed_check_state(&self) -> (bool, u32, u32) {
        self.speed.state()
    }

    /// A chat's latest question's calls, as logged.
    pub fn logged_calls(&self, chat: &RowId) -> Vec<telemetry::CallLog> {
        lock(&self.logged)
            .get(&chat.to_text())
            .cloned()
            .unwrap_or_default()
    }

    /// The log's folder, if the app has given one.
    pub fn log_folder(&self) -> Option<std::path::PathBuf> {
        lock(&self.log_folder).clone()
    }

    /// A finished or failed call, logged with the device's own report when it ran on the phone.
    fn log_call(&self, key: &str, r: &Running, outcome: &Result<Called, AskError>) {
        #[cfg(any(target_os = "ios", feature = "local-model"))]
        let device = if r.on_device {
            use oi_kit_providers::local_inference::probe;
            probe::take_report().map(|d| {
                let mut j = telemetry::device_json(&d);
                let lines = probe::take_backend_lines();
                if !lines.is_empty() {
                    j["backend_lines"] = serde_json::json!(lines);
                }
                j
            })
        } else {
            None
        };
        #[cfg(not(any(target_os = "ios", feature = "local-model")))]
        let device: Option<Json> = None;
        let (input, output, ended) = match outcome {
            Ok(c) if c.cut_off => (c.input_tokens, c.output_tokens, "cut_off".to_owned()),
            Ok(c) => {
                let asks = c.messages.iter().any(|m| {
                    m.content
                        .iter()
                        .any(|x| matches!(x, MessageContent::ToolRequest(_)))
                });
                (
                    c.input_tokens,
                    c.output_tokens,
                    if asks { "lookups" } else { "answer" }.to_owned(),
                )
            }
            Err(e) => (None, None, e.code().to_owned()),
        };
        let call = telemetry::CallLog {
            runs: if r.on_device { "device" } else { "address" },
            model: r.model.clone(),
            file_bytes: r.file_bytes,
            millis: u64::try_from(r.started.elapsed().as_millis()).unwrap_or(u64::MAX),
            input_tokens: input,
            output_tokens: output,
            ended,
            device,
        };
        if let Some(folder) = self.log_folder() {
            telemetry::call(&folder, key, &call);
        }
        let mut logged = lock(&self.logged);
        if logged.len() > 200 && !logged.contains_key(key) {
            logged.clear();
        }
        logged.entry(key.to_owned()).or_default().push(call);
    }

    fn turn_overdue(&self, key: &str) -> bool {
        lock(&self.started)
            .get(key)
            .is_some_and(|t| t.elapsed() > self.limits.turn)
    }

    #[cfg(test)]
    pub(super) fn step_with(
        &self,
        store: &mut Store,
        chat: &RowId,
        today: FullDate,
        model: impl FnOnce() -> Result<Arc<dyn Model>, AskError>,
    ) -> Result<Progress, AskError> {
        // Only the synchronous work for one step runs here. Network and
        // model inference run on the background runtime. A committed tool
        // and its card checkpoint must survive or roll back together.
        crate::edit_group(store, |store| self.advance(store, chat, today, model))
    }

    fn advance(
        &self,
        store: &mut Store,
        chat: &RowId,
        today: FullDate,
        model: impl FnOnce() -> Result<Arc<dyn Model>, AskError>,
    ) -> Result<Progress, AskError> {
        let question_id = store.ask_turn(chat)?.ok_or(AskError::NothingAsked)?;
        let Some(question) = store.open_question(chat)? else {
            return Err(AskError::NothingAsked);
        };
        let key = chat.to_text();

        let cache = store.turn_cache(chat, LIBRARY)?.and_then(|c| {
            let conversation: Conversation = serde_json::from_str(&c.conversation).ok()?;
            let state: TurnState = serde_json::from_str(&c.state).ok()?;
            // A cache for another question, from an abandoned turn, is thrown away.
            (state.question_id == question_id).then_some((conversation, state))
        });
        // An incompatible cache must never replay a saved addition.
        if cache.is_none() && !store.applied_cards(chat)?.is_empty() {
            let line = self
                .stop_current(store, chat)?
                .ok_or(AskError::NothingAsked)?;
            return Ok(Progress::Done(line));
        }
        let (mut conversation, mut state) = match cache {
            Some(c) => c,
            None => {
                // The chat's earlier turns come with the question, so the guidance stays the same for every question.
                let first = guidance::with_earlier(&question, &store.earlier_turns(chat)?);
                (
                    Conversation::new_unvalidated([Message::user().with_text(first)]),
                    TurnState {
                        question_id: question_id.clone(),
                        ..TurnState::default()
                    },
                )
            }
        };

        // 1. A model call in the background.
        let outcome = {
            let mut running = lock(&self.running);
            if running
                .get(&key)
                .is_some_and(|r| r.question_id != question_id)
            {
                if let Some(old) = running.remove(&key) {
                    old.cancel.cancel();
                    lock(&self.started).remove(&key);
                }
            }
            match running.get(&key) {
                None => None,
                Some(r) => {
                    let mut shared = lock(&r.shared);
                    match shared.outcome.take() {
                        None if self.turn_overdue(&key) => {
                            r.cancel.cancel();
                            drop(shared);
                            running.remove(&key);
                            drop(running);
                            return self.finish(
                                store,
                                chat,
                                "",
                                &state,
                                &conversation,
                                Ending::TimedOut,
                            );
                        }
                        None => {
                            let stage = if r.on_device { device_stage() } else { None };
                            return Ok(Progress::Working {
                                looked_up: state.tools.looked_up,
                                partial: spoken(&shared.partial),
                                stage,
                                running: Vec::new(),
                            });
                        }
                        Some(outcome) => {
                            drop(shared);
                            if let Some(r) = running.remove(&key) {
                                self.log_call(&key, &r, &outcome);
                            }
                            Some(outcome)
                        }
                    }
                }
            }
        };
        if let Some(outcome) = outcome {
            // A failed call leaves the turn as it was, so trying again asks the model again.
            let called = outcome?;
            state.calls += 1;
            self.record(
                &key,
                CallStat {
                    millis: called.millis,
                    prompt_bytes: called.prompt_bytes,
                    turn_bytes: called.turn_bytes,
                    input_tokens: called.input_tokens,
                    output_tokens: called.output_tokens,
                },
            );
            if called.cut_off {
                // An answer cut off at the limit, or one that wouldn't stop, is never recorded as an answer: once
                // the model is asked again more firmly, then the turn ends as cut off.
                if state.retried {
                    return self.finish(store, chat, "", &state, &conversation, Ending::CutOff);
                }
                state.retried = true;
            } else {
                for m in called.messages {
                    conversation.push(own_ids(m, &mut state.next_id));
                }
            }
            save(store, chat, &conversation, &state)?;
        }

        // 2. Lookups the model asked for.
        let pending: Vec<_> = pending_tool_requests(conversation.messages())
            .cloned()
            .collect();
        // Reported as they start: this step says which lookups are under way, and the next runs them. Each is
        // what the model asked for; nothing here reads the question.
        if !pending.is_empty() && !state.announced {
            state.announced = true;
            save(store, chat, &conversation, &state)?;
            let running = pending
                .iter()
                .filter_map(|r| r.tool_call.as_ref().ok())
                .map(|call| {
                    tools::preview(
                        store,
                        &call.name,
                        &Json::Object(call.arguments.clone().unwrap_or_default()),
                    )
                })
                .collect();
            return Ok(Progress::Working {
                looked_up: state.tools.looked_up,
                partial: String::new(),
                stage: None,
                running,
            });
        }
        if !pending.is_empty() {
            let mut reply = Message::user();
            let asking_person = self.actor(store)?;
            for request in pending {
                let result = match &request.tool_call {
                    _ if state.tools.looked_up.len() + state.tools.proposals.len() >= MAX_LOOKUPS + 4 => {
                        tools::result_note("That's all the tool calls one question may take. Answer from what you have.")
                    }
                    Err(_) => tools::result_note("That call's arguments couldn't be read. Call the tool again with its arguments as a JSON object."),
                    Ok(call) if proposals::is_write_tool(&call.name) => {
                        let lk = lookup_key(&call.name, call.arguments.as_ref());
                        if state.asked.iter().any(|k| k.ends_with(&format!("|{lk}"))) {
                            tools::result_note("(already proposed that exact change in this turn)")
                        } else {
                            state.asked.push(format!("write:{}|{lk}", call.name));
                            let args = Json::Object(call.arguments.clone().unwrap_or_default());
                            let prop_id = format!("prop_{}", state.tools.proposals.len() + 1);
                            let call = WriteCall { name: &call.name, args: &args, today, id: prop_id };
                            match state.tools.propose(store, chat, asking_person.as_ref(), call)? {
                                WriteReply::Draft(text) | WriteReply::Applied(text) => tools::result_text(text),
                                WriteReply::Note(note) => tools::result_note(&note),
                            }
                        }
                    }
                    _ if state.tools.looked_up.len() >= MAX_LOOKUPS => {
                        tools::result_note("That's all the lookups one question may take. Answer from what you have, or say you couldn't find it.")
                    }
                    // The same lookup with the same arguments again: answered with a note, not run again, so a model
                    // can't spend a question asking one thing five times.
                    Ok(call)
                        if !state.shortened && state.asked.iter().any(|k| k.ends_with(&format!("|{}", lookup_key(&call.name, call.arguments.as_ref()))))
                            || state.asked.iter().filter(|k| k.starts_with(&about_key(&call.name, call.arguments.as_ref()))).count() >= 2 =>
                    {
                        tools::result_note("(same lookup as before in this question: its result is above)")
                    }
                    Ok(call) => {
                        state.asked.push(format!("{}|{}", about_key(&call.name, call.arguments.as_ref()), lookup_key(&call.name, call.arguments.as_ref())));
                        let args = Json::Object(call.arguments.clone().unwrap_or_default());
                        let text = state.tools.lookup(store, &call.name, &args, today)?;
                        tools::result_text(text)
                    }
                };
                reply.add_tool_response_with_metadata(
                    request.id.clone(),
                    Ok(result),
                    request.metadata.as_ref(),
                );
            }
            conversation.push(reply);
            state.announced = false;
            save(store, chat, &conversation, &state)?;
            return Ok(Progress::Working {
                looked_up: state.tools.looked_up,
                partial: String::new(),
                stage: None,
                running: Vec::new(),
            });
        }

        // 3. An answer: recorded as the model wrote it (outside thinking markers). Nothing reads
        // what it says: whether it's right is the model's, with the lookups and the guidance.
        if ends_turn(conversation.messages())
            && LOOK_FIRST_NUDGE.load(std::sync::atomic::Ordering::Relaxed)
            && state.asked.is_empty()
            && !state.nudged
        {
            // An answer about the home that looked nothing up is sent back once: the model is asked to look it up
            // first, and decides. Nothing reads what it said.
            state.nudged = true;
            let mut kept = conversation.messages()[..conversation.len() - 1].to_vec();
            kept.push(Message::user().with_text(LOOK_FIRST.trim()));
            conversation = Conversation::new_unvalidated(kept);
            save(store, chat, &conversation, &state)?;
        } else if ends_turn(conversation.messages()) {
            let written = conversation
                .last()
                .map(|m| m.as_concat_text())
                .unwrap_or_default();
            let text = spoken(&written);
            if text.is_empty()
                && state.tools.proposals.is_empty()
                && !state.retried
                && state.calls < MAX_MODEL_CALLS
            {
                // A thinking model whose thinking block was capped can emit EOS right after `</think>` with
                // no visible text or tool call. Retry once instead of giving up immediately.
                state.retried = true;
                let mut kept = conversation.messages()[..conversation.len() - 1].to_vec();
                kept.push(Message::user().with_text(EMPTY_RETRY));
                conversation = Conversation::new_unvalidated(kept);
                save(store, chat, &conversation, &state)?;
            } else {
                let (text, ending) = if text.is_empty() && !state.tools.proposals.is_empty() {
                    ("Ready for you below.".to_owned(), Ending::Answered)
                } else if text.is_empty() {
                    (text, Ending::GaveUp)
                } else {
                    (text, Ending::Answered)
                };
                return self.finish(store, chat, &text, &state, &conversation, ending);
            }
        }

        // 4. The next model call, unless the turn has had all it may.
        if state.calls >= MAX_MODEL_CALLS {
            if !state.tools.proposals.is_empty() {
                return self.finish(
                    store,
                    chat,
                    "Ready for you below.",
                    &state,
                    &conversation,
                    Ending::Answered,
                );
            }
            return self.finish(store, chat, "", &state, &conversation, Ending::GaveUp);
        }
        if self.turn_overdue(&key) {
            return self.finish(store, chat, "", &state, &conversation, Ending::TimedOut);
        }
        let model = model()?;
        // A warm-up still running is stopped: the question would otherwise wait behind it at a server that takes
        // one call at a time, and its deadline would count the wait. It reads the guidance itself instead.
        self.stop_warm();
        let asking = self.actor(store)?;
        let mut prompt = guidance::prompt_for(
            &Context::read(store, today, asking.as_ref())?,
            model.on_device(),
        );
        if state.retried {
            prompt.push_str(FIRMER);
        }
        let final_step = state.calls + 1 == MAX_MODEL_CALLS && !state.asked.is_empty();
        if final_step {
            prompt.push_str(FINAL_STEP);
        }
        let read_only_device =
            store.role()? == crate::limits::Role::Shared || store.hides_private()?;
        // Strip tools on the final step so smaller models synthesize a plain-text answer
        // instead of emitting another tool call that would exceed MAX_MODEL_CALLS and end in GaveUp.
        // On a shared Family Screen, omit write tools entirely so writes are structurally impossible.
        let tools = if final_step {
            Vec::new()
        } else if read_only_device {
            tools::read_only_tools()
        } else {
            tools::tools()
        };
        if self
            .capture_trace
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            let mut meta = lock(&self.trace_meta);
            meta.entry(key.clone()).or_insert_with(|| {
                let small_guidance = guidance::FORCE_SMALL_GUIDANCE
                    .load(std::sync::atomic::Ordering::Relaxed)
                    || (model.on_device()
                        && guidance::SMALL_GUIDANCE.load(std::sync::atomic::Ordering::Relaxed));
                TraceMeta {
                    system: prompt.clone(),
                    tools: tools::openai_tools(&tools),
                    small_guidance,
                    read_only_device,
                }
            });
        }
        let tools_bytes = serde_json::to_string(&tools).map_or(0, |t| t.len());
        let budget = model
            .context_bytes()
            .saturating_sub(ANSWER_BYTES)
            .saturating_sub(tools_bytes)
            .saturating_sub(prompt.len());
        let (sent, shortened) = fitted(conversation.clone(), budget);
        if shortened != state.shortened {
            state.shortened = shortened;
            save(store, chat, &conversation, &state)?;
        }
        let turn = Turn { conversation: sent };
        let (prompt_bytes, turn_bytes) = (
            prompt.len(),
            turn.conversation
                .iter()
                .map(|m| serde_json::to_string(&m.content).map_or(0, |s| s.len()))
                .sum::<usize>(),
        );
        let cancel = CancellationToken::new();
        let shared = Arc::new(Mutex::new(Shared::default()));
        lock(&self.running).insert(
            key.clone(),
            Running {
                question_id,
                cancel: cancel.clone(),
                shared: shared.clone(),
                model: model.name(),
                on_device: model.on_device(),
                file_bytes: model.file_bytes(),
                started: Instant::now(),
            },
        );
        lock(&self.started).entry(key).or_insert_with(Instant::now);
        let deadline = self.limits.call.unwrap_or_else(|| model.deadline());
        let runtime = self.runtime()?;
        runtime.spawn(async move {
            let started = Instant::now();
            let call = infer(
                model,
                prompt,
                tools,
                turn,
                shared.clone(),
                cancel.clone(),
                None,
            );
            let outcome = match tokio::time::timeout(deadline, call).await {
                Ok(outcome) => outcome.map(|mut c| {
                    c.millis = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
                    c.prompt_bytes = prompt_bytes;
                    c.turn_bytes = turn_bytes;
                    c
                }),
                Err(_) => {
                    cancel.cancel();
                    Err(AskError::TooSlow)
                }
            };
            lock(&shared).outcome = Some(outcome);
        });
        Ok(Progress::Working {
            looked_up: state.tools.looked_up,
            partial: String::new(),
            stage: None,
            running: Vec::new(),
        })
    }

    /// Gets the model ready before anything is asked, in the background, so the first question doesn't pay for it.
    /// A model at an address reads the guidance and lookups every question starts with, and its server keeps them:
    /// twice, with two different last lines, since Ollama keeps a prefix for reuse only once two prompts have shared
    /// it. The model on the device is loaded and reads them once: the library keeps its state where they end, so the
    /// first question reads only its own words. A one-word answer is asked for and dropped. Does nothing while a question or another
    /// warm-up runs. True when one was started.
    pub fn warm(
        &self,
        store: &Store,
        today: FullDate,
        setting: &ModelSetting,
        models: Option<&Path>,
    ) -> Result<bool, AskError> {
        if !lock(&self.running).is_empty() {
            return Ok(false);
        }
        let mut warming = lock(&self.warming);
        if warming
            .as_ref()
            .is_some_and(|(_, done)| !done.load(std::sync::atomic::Ordering::SeqCst))
        {
            return Ok(false);
        }
        let model = setting.model(models)?;
        let (prompt, tools, lines): (String, Vec<Tool>, &[&str]) = if model.keeps_what_it_read() {
            let lines: &[&str] = if model.on_device() {
                &["Reply OK."]
            } else {
                &["Reply OK.", "Say yes."]
            };
            let asking = self.actor(store)?;
            let read_only_device =
                store.role()? == crate::limits::Role::Shared || store.hides_private()?;
            (
                guidance::prompt_for(
                    &Context::read(store, today, asking.as_ref())?,
                    model.on_device(),
                ),
                if read_only_device {
                    tools::read_only_tools()
                } else {
                    tools::tools()
                },
                lines,
            )
        } else {
            ("Answer in one word.".into(), Vec::new(), &["Reply OK."])
        };
        let runtime = self.runtime()?;
        let cancel = CancellationToken::new();
        let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
        *warming = Some((cancel.clone(), done.clone()));
        let deadline = self.limits.call.unwrap_or_else(|| model.deadline());
        runtime.spawn(async move {
            for line in lines {
                let turn = Turn {
                    conversation: Conversation::new_unvalidated([Message::user().with_text(*line)]),
                };
                let shared = Arc::new(Mutex::new(Shared::default()));
                let call = infer(
                    model.clone(),
                    prompt.clone(),
                    tools.clone(),
                    turn,
                    shared,
                    cancel.clone(),
                    Some(1),
                );
                // How it went doesn't matter: a failed warm-up leaves the first question as it would have been.
                let ok = matches!(tokio::time::timeout(deadline, call).await, Ok(Ok(_)));
                if !ok || cancel.is_cancelled() {
                    cancel.cancel();
                    break;
                }
            }
            done.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        Ok(true)
    }

    /// Whether a warm-up is running.
    pub fn is_warming(&self) -> bool {
        lock(&self.warming)
            .as_ref()
            .is_some_and(|(_, done)| !done.load(std::sync::atomic::Ordering::SeqCst))
    }

    /// Stops every model call running, leaving its question waiting to be carried on: iOS refuses the graphics
    /// processor to an app in the background, so nothing runs there. The warm-up stops too. How many were stopped.
    pub fn pause_running(&self) -> usize {
        self.stop_warm();
        let running: Vec<Running> = lock(&self.running).drain().map(|(_, r)| r).collect();
        lock(&self.started).clear();
        for r in &running {
            r.cancel.cancel();
        }
        running.len()
    }

    /// Bench fixtures can have no membership. This needs exclusive access
    /// and cannot replace the person assigned to an actual household.
    pub fn set_fixture_actor(&mut self, person: Option<RowId>) {
        self.fixture_actor = person;
    }

    fn actor(&self, store: &Store) -> Result<Option<RowId>, AskError> {
        Ok(store
            .device_access()?
            .actor()
            .cloned()
            .or_else(|| self.fixture_actor.clone()))
    }

    /// Enables or disables opt-in canonical trace capture (used only by `hf-bench --export-traces`).
    pub fn set_capture_trace(&self, enabled: bool) {
        self.capture_trace
            .store(enabled, std::sync::atomic::Ordering::Relaxed);
        if !enabled {
            lock(&self.trace_meta).clear();
            lock(&self.traces).clear();
        }
    }

    /// Takes the captured canonical trace for a finished chat turn, if trace capture was enabled.
    pub fn take_trace(&self, chat: &RowId) -> Option<CapturedTrace> {
        lock(&self.traces).remove(&chat.to_text())
    }

    /// Lets the model on the device go (iOS warned of low memory, or the app went to the background): the next
    /// question loads it again. A question running keeps it until it ends.
    pub fn release_model(&self) {
        #[cfg(any(target_os = "ios", feature = "local-model"))]
        super::model::device::release();
    }

    /// Stops a warm-up (the Ask tab was left).
    pub fn stop_warm(&self) {
        if let Some((cancel, _)) = lock(&self.warming).take() {
            cancel.cancel();
        }
    }

    /// Starts a test of a model in the background: a word asked for, to see that it answers. Returns the test's
    /// id, for [`Asker::test_result`]. Nothing of the household is sent.
    pub fn start_test(
        &self,
        setting: &ModelSetting,
        models: Option<&Path>,
    ) -> Result<String, AskError> {
        let model = setting.model(models)?;
        let runtime = self.runtime()?;
        let id = RowId::random().to_text();
        let slot: TestSlot = Arc::new(Mutex::new(None));
        {
            let mut tests = lock(&self.tests);
            if tests.len() >= MAX_TESTS {
                tests.remove(0);
            }
            tests.push((id.clone(), slot.clone()));
        }
        let deadline = self.limits.call.unwrap_or(TEST_TIMEOUT).min(TEST_TIMEOUT);
        runtime.spawn(async move {
            let started = Instant::now();
            let turn = Turn {
                conversation: Conversation::new_unvalidated([Message::user().with_text("Say OK.")]),
            };
            let shared = Arc::new(Mutex::new(Shared::default()));
            let cancel = CancellationToken::new();
            let call = infer(
                model,
                "Answer in one word.".into(),
                Vec::new(),
                turn,
                shared,
                cancel.clone(),
                None,
            );
            let result = match tokio::time::timeout(deadline, call).await {
                Ok(r) => r.map(|_| started.elapsed()),
                Err(_) => {
                    cancel.cancel();
                    Err(AskError::Unreachable)
                }
            };
            *lock(&slot) = Some(result);
        });
        Ok(id)
    }

    /// A test's result: `None` while it runs; once collected it's forgotten.
    pub fn test_result(&self, id: &str) -> Result<Option<Duration>, AskError> {
        let mut tests = lock(&self.tests);
        let Some(at) = tests.iter().position(|(t, _)| t == id) else {
            return Err(AskError::NoSuchTest);
        };
        let done = lock(&tests[at].1).take();
        match done {
            None => Ok(None),
            Some(result) => {
                tests.remove(at);
                result.map(Some)
            }
        }
    }
}

/// What the model on the device is doing now, from the library's probe.
fn device_stage() -> Option<super::DeviceStage> {
    #[cfg(any(target_os = "ios", feature = "local-model"))]
    {
        use oi_kit_providers::local_inference::probe::{self, Stage};
        return match probe::stage() {
            Stage::Idle => None,
            Stage::Loading => Some(super::DeviceStage::Loading),
            Stage::Reading { done, total } => Some(super::DeviceStage::Reading { done, total }),
            Stage::Thinking { tokens } => Some(super::DeviceStage::Thinking { tokens }),
            Stage::Writing { tokens } => Some(super::DeviceStage::Writing { tokens }),
        };
    }
    #[allow(unreachable_code)]
    None
}

/// A message from the model with every lookup it asks for given our own id, so a server that repeats an id can't
/// make a later request look answered; and no more than [`MAX_CALLS_PER_ROUND`] of them.
fn own_ids(mut message: Message, next: &mut u32) -> Message {
    let mut kept = 0;
    message.content.retain_mut(|c| match c {
        MessageContent::ToolRequest(r) => {
            kept += 1;
            if kept > MAX_CALLS_PER_ROUND {
                return false;
            }
            *next = next.saturating_add(1);
            r.id = format!("hf_{next}");
            true
        }
        _ => true,
    });
    message
}

/// Whether an answer going round is cut off (on, as shipped); off only to measure what the model does without it.
pub(super) static REPEAT_CUT: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(true);

/// A bounded stream guard. Only a continuous loop can trip it. Seeing
/// the same description on two different days is legitimate. Stop the
/// whole call on a loop, just as at the byte limit. Never edit its lines.
pub(super) fn repeating(text: &str) -> bool {
    let text = text.rsplit_once("</think>").map_or(text, |(_, a)| a);
    let bytes = text.as_bytes();
    let n = bytes.len();
    (60..=192.min(n / 3)).any(|size| {
        let last = &bytes[n - size..];
        last == &bytes[n - 2 * size..n - size]
            && last == &bytes[n - 3 * size..n - 2 * size]
            && last.iter().any(|b| !b.is_ascii_whitespace())
    })
}

/// Keep the answer channel as written, including formatting, spacing and
/// repeated lines. Some models close an implicit thought before answering.
pub(super) fn spoken(text: &str) -> String {
    let answer = text.rsplit_once("</think>").map_or(text, |(_, a)| a);
    answer
        .split_once("<think>")
        .map_or(answer, |(a, _)| a)
        .trim()
        .to_owned()
}

/// A lookup and its arguments as one string, to tell a repeat (arguments in sorted order, case and spaces aside).
fn lookup_key(name: &str, args: Option<&serde_json::Map<String, Json>>) -> String {
    let mut parts: Vec<String> = args
        .map(|m| {
            m.iter()
                .map(|(k, v)| {
                    let v = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
                    format!(
                        "{k}={}",
                        v.to_lowercase()
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    parts.sort();
    format!("{name}({})", parts.join(","))
}

/// A lookup and whom it's about ("history:nora"), to stop a model fishing with one lookup about one name: the
/// third such call in a question is answered with a note.
fn about_key(name: &str, args: Option<&serde_json::Map<String, Json>>) -> String {
    let main = args
        .and_then(|m| {
            ["name", "about", "what", "words", "entity"]
                .iter()
                .find_map(|k| m.get(*k))
        })
        .and_then(Json::as_str)
        .map(|s| s.trim().to_lowercase())
        .unwrap_or_default();
    format!("{name}:{main}")
}

fn load_state(store: &Store, chat: &RowId) -> Result<TurnState, AskError> {
    Ok(store
        .turn_cache(chat, LIBRARY)?
        .and_then(|c| serde_json::from_str(&c.state).ok())
        .unwrap_or_default())
}

fn save(
    store: &mut Store,
    chat: &RowId,
    conversation: &Conversation,
    state: &TurnState,
) -> Result<(), AskError> {
    #[cfg(test)]
    if state.tools.proposals.iter().any(|card| {
        matches!(
            card.status,
            super::ProposalStatus::Applied { auto: true, .. }
        )
    }) {
        super::tests::before_automatic_checkpoint();
    }
    let conversation = serde_json::to_string(conversation).map_err(|_| AskError::ModelFailed)?;
    let state = serde_json::to_string(state).map_err(|_| AskError::ModelFailed)?;
    store.set_turn_cache(
        chat,
        LIBRARY,
        &TurnCache {
            conversation,
            state,
        },
    )
}

/// The turn within `budget` bytes, counting everything in it: the model's requests as well as the lookups'
/// answers. The oldest answers are shortened first, to a note saying so; then the oldest rounds (a request and
/// its answers) are taken out whole. The question and the latest message are always kept. Says whether anything
/// was shortened or taken out.
fn fitted(mut conversation: Conversation, budget: usize) -> (Conversation, bool) {
    fn size(c: &Conversation) -> usize {
        c.iter()
            .map(|m| serde_json::to_string(&m.content).map_or(0, |s| s.len()))
            .sum()
    }
    let n = conversation.len();
    if size(&conversation) <= budget {
        return (conversation, false);
    }
    for i in 1..n.saturating_sub(1) {
        if size(&conversation) <= budget {
            return (conversation, true);
        }
        if let Some(m) = conversation.messages_mut().get_mut(i) {
            for c in m.content.iter_mut() {
                if let MessageContent::ToolResponse(r) = c {
                    r.tool_result = Ok(tools::result_note(
                        "Shortened to fit. Look it up again if it's needed.",
                    ));
                }
            }
        }
    }
    // Still too big: whole rounds out, oldest first, keeping the question (first) and the latest message.
    while size(&conversation) > budget && conversation.len() > 3 {
        conversation.messages_mut().remove(1);
        // A round is a request and the answers to it; never leave answers whose request has gone.
        while conversation.len() > 2
            && conversation
                .messages()
                .get(1)
                .is_some_and(|m| m.is_tool_response())
        {
            conversation.messages_mut().remove(1);
        }
    }
    (conversation, true)
}

/// One model call through the library: the guidance and the lookups, then the inference step, with what the
/// model writes collected as it comes, up to [`MAX_PARTIAL`] bytes; past that the call is cut off.
async fn infer(
    model: Arc<dyn Model>,
    prompt: String,
    tools: Vec<Tool>,
    turn: Turn,
    shared: Arc<Mutex<Shared>>,
    cancel: CancellationToken,
    max_tokens: Option<i32>,
) -> Result<Called, AskError> {
    let failure = Arc::new(Mutex::new(None));
    let provider: Arc<dyn Provider> = Arc::new(Watched {
        inner: model.provider().await?,
        failure: failure.clone(),
    });
    let config = match max_tokens {
        Some(m) => model.config().with_max_tokens(Some(m)),
        None => model.config(),
    };
    let inference = Arc::new(InferenceRunner::<Turn, Effect>::new(provider, config));
    // Its own token, so the flood check can cut this call off without it looking like the person's Stop.
    let call_cancel = cancel.child_token();
    let machine = StateMachine::new(
        vec![
            Step::Operation(Arc::new(Guide { prompt, tools })),
            Step::Inference(inference),
        ],
        call_cancel.clone(),
    );
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let emit = Emitter::new(tx, CancellationToken::new());
    let flooded = std::sync::atomic::AtomicBool::new(false);
    let run = async {
        let emit = emit;
        machine.step(&turn, &emit).await
    };
    let collect = async {
        while let Some(event) = rx.recv().await {
            if let AgentEvent::Message(m) = event {
                if m.role == Role::Assistant {
                    let words: String = m.content.iter().filter_map(|c| c.as_text()).collect();
                    let mut shared = lock(&shared);
                    if shared.partial.len().saturating_add(words.len()) > MAX_PARTIAL {
                        flooded.store(true, std::sync::atomic::Ordering::SeqCst);
                        call_cancel.cancel();
                    } else {
                        shared.partial.push_str(&words);
                        // Words that come round again: the call is cut off there, as one that wouldn't stop.
                        if REPEAT_CUT.load(std::sync::atomic::Ordering::Relaxed)
                            && repeating(&shared.partial)
                        {
                            flooded.store(true, std::sync::atomic::Ordering::SeqCst);
                            call_cancel.cancel();
                        }
                    }
                }
            }
        }
    };
    let (result, ()) = tokio::join!(run, collect);
    if flooded.load(std::sync::atomic::Ordering::SeqCst) {
        return Ok(Called {
            messages: Vec::new(),
            cut_off: true,
            input_tokens: None,
            output_tokens: None,
            millis: 0,
            prompt_bytes: 0,
            turn_bytes: 0,
        });
    }
    let result =
        result.map_err(|_| model.failure(&ProviderError::ExecutionError(String::new())))?;
    if result.status == RunStatus::Cancelled {
        return Err(AskError::NothingAsked);
    }
    let mut messages = Vec::new();
    let mut cut_off = false;
    let (mut input_tokens, mut output_tokens) = (None, None);
    for e in result.effects {
        match e {
            Effect::Message(m) => {
                cut_off |= m.metadata.output_token_limit_reached;
                messages.push(*m);
            }
            Effect::Usage(u) => {
                input_tokens = u.usage.input_tokens.or(input_tokens);
                output_tokens = u.usage.output_tokens.or(output_tokens);
                cut_off |= u
                    .finish_reasons
                    .as_ref()
                    .is_some_and(|r| r.iter().any(|r| r == "length"));
                cut_off |= u
                    .usage
                    .output_tokens
                    .is_some_and(|t| t >= i64::from(model.max_answer_tokens()));
            }
        }
    }
    if messages.iter().any(|m| m.error_kind().is_some()) {
        let e = lock(&failure)
            .take()
            .unwrap_or(ProviderError::ExecutionError(String::new()));
        return Err(model.failure(&e));
    }
    // A request for lookups that ran to the limit is kept: what was cut is the words, and lookups still answer.
    let asks_lookups = messages.iter().any(|m| {
        m.content
            .iter()
            .any(|c| matches!(c, MessageContent::ToolRequest(_)))
    });
    Ok(Called {
        messages,
        cut_off: cut_off && !asks_lookups,
        input_tokens,
        output_tokens,
        millis: 0,
        prompt_bytes: 0,
        turn_bytes: 0,
    })
}

/// Splits raw assistant text into `(thinking_blocks, visible_text)`, handling both paired
/// `<think>...</think>` tags and Qwen-style leading `... </think>` blocks.
fn extract_thinking_and_text(raw: &str) -> (Vec<String>, String) {
    let mut thoughts = Vec::new();
    let mut visible = String::new();
    let mut rest = raw;

    // Handle a bare closing `</think>` with no preceding `<think>` (some servers strip the opening tag).
    if let Some((before, after)) = rest.split_once("</think>") {
        if !before.contains("<think>") {
            let t = before.trim();
            if !t.is_empty() {
                thoughts.push(t.to_owned());
            }
            rest = after;
        }
    }

    while let Some((before, after_open)) = rest.split_once("<think>") {
        visible.push_str(before);
        if let Some((thought, after_close)) = after_open.split_once("</think>") {
            let t = thought.trim();
            if !t.is_empty() {
                thoughts.push(t.to_owned());
            }
            rest = after_close;
        } else {
            // Unclosed trailing `<think>` — preserve it as thinking, keep it out of visible text.
            let t = after_open.trim();
            if !t.is_empty() {
                thoughts.push(t.to_owned());
            }
            rest = "";
            break;
        }
    }
    visible.push_str(rest);
    (thoughts, visible.trim().to_owned())
}

/// Converts an `oi_kit` `Conversation` into canonical OpenAI/HuggingFace training messages:
/// - `user` messages stay `role: "user"`
/// - `assistant` messages preserve full `reasoning_content` (structured `Thinking` + inline `<think>`)
///   alongside clean `content` and `tool_calls`
/// - `ToolResponse` items are split into individual `role: "tool"` messages with `tool_call_id` + `name`.
fn build_trace_messages(conversation: &Conversation) -> Vec<TraceMessage> {
    let mut out = Vec::new();
    let mut id_to_name: HashMap<String, String> = HashMap::new();

    for msg in conversation.messages() {
        match msg.role {
            Role::User => {
                let mut user_texts = Vec::new();
                for block in &msg.content {
                    match block {
                        MessageContent::ToolResponse(resp) => {
                            let text = block.as_tool_response_text().unwrap_or_else(|| match &resp
                                .tool_result
                            {
                                Ok(_) => String::new(),
                                Err(e) => format!("error: {e}"),
                            });
                            out.push(TraceMessage {
                                role: "tool".into(),
                                content: Some(text),
                                reasoning_content: None,
                                tool_calls: Vec::new(),
                                tool_call_id: Some(resp.id.clone()),
                                name: id_to_name.get(&resp.id).cloned(),
                            });
                        }
                        MessageContent::Text(t) if !t.text.is_empty() => {
                            user_texts.push(t.text.as_str());
                        }
                        _ => {}
                    }
                }
                if !user_texts.is_empty() {
                    out.push(TraceMessage {
                        role: "user".into(),
                        content: Some(user_texts.join("\n")),
                        reasoning_content: None,
                        tool_calls: Vec::new(),
                        tool_call_id: None,
                        name: None,
                    });
                }
            }
            Role::Assistant => {
                let mut thoughts = Vec::new();
                let mut visible_parts = Vec::new();
                let mut tool_calls = Vec::new();

                for block in &msg.content {
                    match block {
                        MessageContent::Thinking(t) => {
                            let s = t.thinking.trim();
                            if !s.is_empty() {
                                thoughts.push(s.to_owned());
                            }
                        }
                        MessageContent::Text(t) => {
                            let (inline_thoughts, vis) = extract_thinking_and_text(&t.text);
                            thoughts.extend(inline_thoughts);
                            if !vis.is_empty() {
                                visible_parts.push(vis);
                            }
                        }
                        MessageContent::ToolRequest(req) => {
                            if let Ok(call) = &req.tool_call {
                                let name = call.name.to_string();
                                id_to_name.insert(req.id.clone(), name.clone());
                                let args = Json::Object(call.arguments.clone().unwrap_or_default());
                                tool_calls.push(TraceToolCall {
                                    id: req.id.clone(),
                                    kind: "function".into(),
                                    function: TraceFunctionCall {
                                        name,
                                        arguments: args,
                                    },
                                });
                            }
                        }
                        _ => {}
                    }
                }

                let content_str = visible_parts.join("\n");
                let content = if content_str.is_empty() {
                    None
                } else {
                    Some(content_str)
                };
                let reasoning_str = thoughts.join("\n\n");
                let reasoning_content = if reasoning_str.is_empty() {
                    None
                } else {
                    Some(reasoning_str)
                };
                if content.is_some() || reasoning_content.is_some() || !tool_calls.is_empty() {
                    out.push(TraceMessage {
                        role: "assistant".into(),
                        content,
                        reasoning_content,
                        tool_calls,
                        tool_call_id: None,
                        name: None,
                    });
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    #[test]
    fn tool_calls_stay_under_the_original_turn_cache_keys() {
        let old = serde_json::json!({
            "question_id":"a", "calls":1, "retried":false, "next_id":2,
            "looked_up":[]
        });
        let mut turn: TurnState = serde_json::from_value(old.clone()).unwrap();
        assert_eq!(turn.calls, 1);
        assert!(turn.tools.looked_up.is_empty() && turn.tools.proposals.is_empty());
        let mut current = old;
        current["unresolved"] = serde_json::json!([RowId::random().to_text()]);
        current["proposals"] = serde_json::json!([]);
        turn = serde_json::from_value(current.clone()).unwrap();
        let saved = serde_json::to_value(turn).unwrap();
        assert!(saved.get("tools").is_none());
        for name in [
            "looked_up",
            "unresolved",
            "proposals",
            "question_id",
            "calls",
        ] {
            assert_eq!(saved[name], current[name]);
        }
    }
}
