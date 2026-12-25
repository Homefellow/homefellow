//! Ask (docs/architecture.md, "Ask"): a chat that looks things up in the home, the calendar and the to-dos, and
//! answers. Each approved change or automatic addition saves one household entry with Ask provenance.
//!
//! Everything from Goose's agent library (the `oi-kit-*` crates, pinned exactly in Cargo.toml) stays inside this
//! module, so a new release of the library touches one place:
//!
//! | Ours, stable | The library's, inside |
//! |---|---|
//! | [`ModelSetting`]: a model at an address, or a small model on the device | its providers (`model.rs`) |
//! | the lookups, registered from their descriptions (`tools.rs`) | rmcp's tool types |
//! | the guidance, in `guidance.txt` | how a system prompt reaches the model |
//! | `Asker::step`: one step at a time, driven by the app | its state machine, session and effects (`engine.rs`) |
//! | each chat in `chat` and `chat_message` (this device only) | its conversation, cached in `chat_turn`, thrown away freely |
//! | [`AskError`]: what went wrong, typed | its errors, which are English sentences |
//!
//! A step never holds the caller for a model call: lookups run at once on the caller's thread (the store isn't
//! shared across threads), and a model call runs in the background while the app asks again for progress.

pub mod catalog;
mod chat;
pub mod hub;
pub(crate) mod ownership;
mod pending;
#[cfg(any(feature = "agent", target_os = "ios", target_os = "wasi"))]
mod turn;
#[cfg(target_os = "wasi")]
pub use turn::{LocalTool, TurnTools};
pub mod proposals;
mod setting;
#[cfg_attr(not(any(feature = "agent", target_os = "ios")), allow(dead_code))]
pub mod telemetry;
// Without the agent, the parts only the agent uses (the turn's cache, the guidance, the tools) go unused.
#[cfg_attr(not(any(feature = "agent", target_os = "ios")), allow(dead_code))]
pub mod guidance;
#[cfg_attr(
    not(any(feature = "agent", target_os = "ios")),
    allow(dead_code, unused_imports)
)]
mod tools;

// The agent itself: in every iPhone build, and on a computer with the `agent` feature (see Cargo.toml for why it
// is off by default there). Without it, asking and reading chats work, and a step says Ask isn't in this build.
#[cfg(any(feature = "agent", target_os = "ios"))]
mod engine;
#[cfg(any(feature = "agent", target_os = "ios"))]
mod model;
#[cfg(all(test, any(feature = "agent", target_os = "ios")))]
mod real_check;
#[cfg(any(feature = "agent", target_os = "ios"))]
mod speed;
#[cfg(not(any(feature = "agent", target_os = "ios")))]
mod stub;
#[cfg(all(test, any(feature = "agent", target_os = "ios")))]
mod tests;

pub use chat::{ChatLine, ChatSummary, Ending, LookedUp, Speaker, MAX_QUESTION};
#[cfg(any(feature = "agent", target_os = "ios"))]
pub use engine::{
    Asker, CallStat, CapturedTrace, Limits, TraceFunctionCall, TraceMessage, TraceToolCall,
};
#[cfg(any(feature = "agent", target_os = "ios"))]
pub use model::{
    set_bench_api_key, set_bench_runtime_params, set_bench_seed, DEFAULT_VISIBLE_TOKENS,
    DESKTOP_CONTEXT_BYTES, PHONE_CONTEXT_BYTES, REMOTE_CONTEXT_BYTES, SHORT_THINKING_TOKENS,
};
pub use proposals::{ActionProposal, ProposalDomain, ProposalField, ProposalStatus, WRITE_TOOLS};
#[cfg(any(feature = "agent", target_os = "ios"))]
pub use speed::SpeedCheck;
#[cfg(not(any(feature = "agent", target_os = "ios")))]
pub use stub::Asker;

/// Every code an [`AskError`] can have, for a caller's own list to be checked against.
pub const ERROR_CODES: &[&str] = &[
    "ask_no_model",
    "ask_unreachable",
    "ask_model_failed",
    "ask_model_broken",
    "ask_bad_question",
    "ask_question_too_long",
    "ask_bad_address",
    "ask_no_such_chat",
    "ask_nothing_asked",
    "ask_too_slow",
    "ask_not_home_network",
    "ask_no_such_test",
    "ask_no_such_proposal",
    "ask_proposal_already_handled",
    "ask_unavailable",
    "ask_core",
];
pub use setting::{
    on_home_network, AskChangesMode, AskChangesPolicy, ModelSetting, Thinking, ON_DEVICE_CONTEXT,
};

/// Whether this build has the agent, so it can answer.
pub const AGENT: bool = cfg!(any(feature = "agent", target_os = "ios"));
/// The most model calls one question may take: up to seven rounds of lookups/writes, then the answer.
pub const MAX_MODEL_CALLS: usize = 8;
/// The most lookups one question may run; any more are answered with a note to answer from what it has.
pub const MAX_LOOKUPS: usize = 8;
/// The most lookups one model call may ask for at once; any more are dropped from what it asked.
pub const MAX_CALLS_PER_ROUND: usize = 3;
/// The most of an answer kept while it's written, in bytes. A model still writing past it is cut off.
pub const MAX_PARTIAL: usize = 8 * 1024;

/// Where a question has got to.
#[derive(Debug, Clone, PartialEq)]
pub enum Progress {
    /// Still working: what it has looked at so far, and what the model has written of its next message.
    Working {
        /// The lookups run so far, in order.
        looked_up: Vec<LookedUp>,
        /// The words written so far. Empty while it reads or looks things up.
        partial: String,
        /// For the model on the device, what it's doing now, from llama.cpp.
        stage: Option<DeviceStage>,
        /// The lookups the model has asked for that are under way: reported as they start, before they run.
        running: Vec<LookedUp>,
    },
    /// The turn ended, with this line recorded.
    Done(ChatLine),
}

/// What the model on the device is doing now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "doing", rename_all = "snake_case")]
pub enum DeviceStage {
    /// Loading the model's file.
    Loading,
    /// Reading the question, the guidance and what it looked up: tokens done of total.
    Reading { done: u32, total: u32 },
    /// Thinking: tokens so far.
    Thinking { tokens: u32 },
    /// Writing: tokens so far.
    Writing { tokens: u32 },
}

use crate::error::CoreError;

/// What went wrong with an ask, by kind, so the app can say it in the design's words. Never shown as an answer.
#[derive(Debug)]
pub enum AskError {
    /// No model is chosen yet, or the file for the one on the device isn't there.
    NoModel,
    /// The model at an address couldn't be reached: nothing answered there, or it took too long.
    Unreachable,
    /// Something answered at the address, but not as a model that could take the question (a wrong address or
    /// model name, a refusal, or the model's own failure).
    ModelFailed,
    /// The model on the device couldn't be loaded or run.
    ModelBroken,
    /// The question is blank.
    BadQuestion,
    /// The question is longer than [`MAX_QUESTION`] bytes once trimmed.
    QuestionTooLong,
    /// The address isn't one Ask can use (not `http://` or `https://`, or the model name is blank or too long).
    BadAddress,
    /// No chat with that id on this device.
    NoSuchChat,
    /// The chat has no question waiting for an answer.
    NothingAsked,
    /// The model took longer than a call may (a silent server, or a model that never starts).
    TooSlow,
    /// A plain `http://` address that isn't on the home network.
    NotHomeNetwork,
    /// No test of a model with that id is running or waiting to be collected.
    NoSuchTest,
    /// No write proposal with that id exists on that chat message.
    NoSuchProposal,
    /// That write proposal was already confirmed, dismissed, or undone.
    ProposalAlreadyHandled,
    /// This build has no agent (a computer build without the `agent` feature).
    Unavailable,
    /// The household's database failed.
    Core(CoreError),
}

impl AskError {
    /// A short, stable word for the error, for the app's typed refusals.
    pub fn code(&self) -> &'static str {
        match self {
            AskError::NoModel => "ask_no_model",
            AskError::Unreachable => "ask_unreachable",
            AskError::ModelFailed => "ask_model_failed",
            AskError::ModelBroken => "ask_model_broken",
            AskError::BadQuestion => "ask_bad_question",
            AskError::QuestionTooLong => "ask_question_too_long",
            AskError::BadAddress => "ask_bad_address",
            AskError::NoSuchChat => "ask_no_such_chat",
            AskError::NothingAsked => "ask_nothing_asked",
            AskError::TooSlow => "ask_too_slow",
            AskError::NotHomeNetwork => "ask_not_home_network",
            AskError::NoSuchTest => "ask_no_such_test",
            AskError::NoSuchProposal => "ask_no_such_proposal",
            AskError::ProposalAlreadyHandled => "ask_proposal_already_handled",
            AskError::Unavailable => "ask_unavailable",
            AskError::Core(_) => "ask_core",
        }
    }
}

impl std::fmt::Display for AskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AskError::NoModel => write!(f, "no model is chosen, or its file isn't there"),
            AskError::Unreachable => write!(f, "the model's address couldn't be reached"),
            AskError::ModelFailed => write!(f, "the model at the address failed to answer"),
            AskError::ModelBroken => write!(f, "the model on the device couldn't be loaded"),
            AskError::BadQuestion => write!(f, "the question is blank"),
            AskError::QuestionTooLong => {
                write!(f, "the question is longer than {MAX_QUESTION} bytes")
            }
            AskError::BadAddress => write!(f, "the address or model name can't be used"),
            AskError::NoSuchChat => write!(f, "no such chat"),
            AskError::NothingAsked => write!(f, "nothing is waiting for an answer"),
            AskError::TooSlow => write!(f, "the model took too long to answer"),
            AskError::NotHomeNetwork => {
                write!(f, "plain http is only for an address on the home network")
            }
            AskError::NoSuchTest => write!(f, "no such test of a model"),
            AskError::NoSuchProposal => write!(f, "no such proposed change on that message"),
            AskError::ProposalAlreadyHandled => {
                write!(f, "that proposed change has already been handled")
            }
            AskError::Unavailable => write!(f, "this build has no agent"),
            AskError::Core(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for AskError {}

impl From<CoreError> for AskError {
    fn from(e: CoreError) -> Self {
        AskError::Core(e)
    }
}

impl From<rusqlite::Error> for AskError {
    fn from(e: rusqlite::Error) -> Self {
        AskError::Core(CoreError::from(e))
    }
}

impl Asker {
    /// Original V1 API for callers without a late continuation.
    pub fn ask(
        &self,
        store: &mut crate::Store,
        chat: Option<&homefellow_protocol::RowId>,
        question: &str,
    ) -> Result<homefellow_protocol::RowId, AskError> {
        self.begin_question(store, chat, question)
            .map(|(chat, _)| chat)
    }

    pub fn step(
        &self,
        store: &mut crate::Store,
        chat: &homefellow_protocol::RowId,
        today: homefellow_protocol::FullDate,
        setting: &ModelSetting,
        models: Option<&std::path::Path>,
    ) -> Result<Progress, AskError> {
        self.step_for(store, chat, today, setting, models, None)
    }

    pub fn stop(
        &self,
        store: &mut crate::Store,
        chat: &homefellow_protocol::RowId,
    ) -> Result<Option<ChatLine>, AskError> {
        self.stop_for(store, chat, None)
    }

    /// Check the selected message and stop in a single transaction. A
    /// delayed Stop must not cancel a later question in the same chat.
    pub fn stop_for(
        &self,
        store: &mut crate::Store,
        chat: &homefellow_protocol::RowId,
        expected: Option<&homefellow_protocol::RowId>,
    ) -> Result<Option<ChatLine>, AskError> {
        crate::edit_group(store, |store| {
            store.check_question(chat, expected)?;
            self.stop_current(store, chat)
        })
    }
}
