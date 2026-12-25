//! One browser Ask turn. The household and its permissions remain in the WASI
//! core. Wllama (or a recorded provider) and the existing tool bridge are the
//! only two host callbacks. Never keep either callback across turns.
#![cfg(target_arch = "wasm32")]
// oi-kit accepts Arc even for its single-threaded, ?Send WASM traits.
#![allow(clippy::arc_with_non_send_sync)]

use std::{cell::Cell, sync::Arc};

use anyhow::{anyhow, ensure, Result};
use async_trait::async_trait;
use js_sys::{Function, Promise};
use oi_kit_agent::{
    inference::{InferenceEffect, InferenceRunner},
    machine::{MachineSession, StateMachine, Step},
    operation::{
        applied, ends_turn, not_applicable, Emitter, MachineEffect, Operation, OperationResult,
    },
    tool_call_state::pending_tool_requests,
};
use oi_kit_provider_types::{
    base::{stream_from_single_message, MessageStream, Provider},
    conversation::{
        message::{Message, ToolRequest},
        token_usage::{ProviderUsage, Usage},
        Conversation,
    },
    errors::ProviderError,
    model::ModelConfig,
};
use rmcp::model::{CallToolRequestParams, CallToolResult, ContentBlock, Tool};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Map, Value};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[derive(Deserialize)]
struct Guide {
    system: String,
    tools: Vec<Tool>,
    max_calls: usize,
    max_lookups: usize,
    max_per_round: usize,
}

#[derive(Deserialize)]
struct Reply {
    content: String,
    #[serde(default)]
    tool_calls: Vec<Call>,
}

#[derive(Deserialize)]
struct Call {
    function: Arguments,
}

#[derive(Deserialize)]
struct Arguments {
    name: String,
    arguments: String,
}

#[derive(Deserialize)]
struct Results {
    messages: Vec<Output>,
    drafts: usize,
}

#[derive(Deserialize)]
struct Output {
    tool_call_id: String,
    content: String,
}

// Only structured messages cross this boundary. The UI keeps the original
// exception (including AbortError) and surfaces it to the caller.
async fn host<T: DeserializeOwned>(callback: &Function, input: Value) -> Result<T> {
    let failed = |_| anyhow!("Ask couldn't complete the browser request.");
    let promise = callback
        .call1(&JsValue::UNDEFINED, &input.to_string().into())
        .map_err(failed)?;
    let value = JsFuture::from(Promise::resolve(&promise))
        .await
        .map_err(failed)?;
    Ok(serde_json::from_str(
        &value
            .as_string()
            .ok_or_else(|| anyhow!("Invalid Ask result."))?,
    )?)
}

fn call_json(request: &ToolRequest) -> Result<Value> {
    let call = request
        .tool_call
        .as_ref()
        .map_err(|_| anyhow!("Invalid Ask tool."))?;
    Ok(json!({"type":"function","id":request.id,
        "function":{"name":call.name,"arguments":serde_json::to_string(&call.arguments)?}}))
}

// Wllama wants text strings and one tool message per call. oi-kit groups
// results into a single user message, even for a batch of multiple calls.
fn prompt(system: &str, messages: &[Message]) -> Result<Vec<Value>> {
    let mut out = vec![json!({"role":"system","content":system})];
    for message in messages {
        if message.is_tool_response() {
            for part in &message.content {
                if let Some(result) = part.as_tool_response() {
                    let text = part
                        .as_tool_response_text()
                        .ok_or_else(|| anyhow!("Invalid tool result."))?;
                    out.push(json!({"role":"tool","tool_call_id":result.id,"content":text}));
                }
            }
        } else {
            let mut row = json!({"role":message.role,"content":message.as_concat_text()});
            let calls = message
                .content
                .iter()
                .filter_map(|p| p.as_tool_request())
                .map(call_json)
                .collect::<Result<Vec<_>>>()?;
            if !calls.is_empty() {
                row["tool_calls"] = Value::Array(calls);
            }
            out.push(row);
        }
    }
    Ok(out)
}

struct Browser {
    guide: Guide,
    generate: Function,
    dispatch: Function,
    rounds: Cell<usize>,
    lookups: Cell<usize>,
    drafted: Cell<bool>,
    failure: Cell<Option<anyhow::Error>>,
}

impl Browser {
    async fn complete(
        &self,
        system: &str,
        messages: &[Message],
        tools: &[Tool],
    ) -> Result<Message> {
        let round = self.rounds.get() + 1;
        ensure!(
            round <= self.guide.max_calls,
            "Ask reached the lookup limit. Try a more specific question."
        );
        self.rounds.set(round);
        let input = json!({"messages": prompt(system, messages)?, "round":round});
        let reply: Reply = host(&self.generate, input).await?;
        let count = reply.tool_calls.len();
        ensure!(
            count <= self.guide.max_per_round
                && self.lookups.get() + count <= self.guide.max_lookups,
            "Ask reached the lookup limit."
        );
        ensure!(
            count != 0 || !reply.content.trim().is_empty() || self.drafted.get(),
            "Ask returned no answer. Try asking another way."
        );
        let mut message = Message::assistant();
        if !reply.content.is_empty() {
            message = message.with_text(reply.content);
        }
        // Validate every call before oi-kit sees the batch. Own the IDs as
        // native Ask does, so repeated provider IDs can't hide another call.
        for (i, call) in reply.tool_calls.into_iter().enumerate() {
            let Arguments { name, arguments } = call.function;
            ensure!(
                tools.iter().any(|t| t.name == name),
                "This tool is unavailable."
            );
            let args: Map<String, Value> = serde_json::from_str(if arguments.is_empty() {
                "{}"
            } else {
                &arguments
            })
            // A serde type error can include the entire model-supplied value.
            .map_err(|_| anyhow!("Ask couldn't read the tool arguments."))?;
            let request = CallToolRequestParams::new(name).with_arguments(args);
            message = message.with_tool_request(format!("ask-{round}-{i}"), Ok(request));
        }
        Ok(message)
    }
}

#[async_trait(?Send)]
impl Provider for Browser {
    fn get_name(&self) -> &str {
        "homefellow-browser"
    }

    async fn stream(
        &self,
        config: &ModelConfig,
        system: &str,
        messages: &[Message],
        tools: &[Tool],
    ) -> Result<MessageStream, ProviderError> {
        // Streaming text stays on the UI side. Only complete structured
        // requests can advance the state machine or reach a household tool.
        let reply = self
            .complete(system, messages, tools)
            .await
            .map_err(|error| {
                self.failure.set(Some(error));
                ProviderError::ExecutionError("Browser inference failed.".into())
            })?;
        Ok(stream_from_single_message(
            reply,
            ProviderUsage::new(config.model_name.clone(), Usage::default()),
        ))
    }
}

#[async_trait(?Send)]
impl Operation<Turn, Effect> for Browser {
    fn name(&self) -> &'static str {
        "homefellow_tools"
    }

    async fn inference_tools(&self, _: &Turn) -> Result<Vec<Tool>> {
        Ok(self.guide.tools.clone())
    }

    async fn prompt_parts(&self, _: &Turn, _: &Conversation) -> Result<Vec<(String, String)>> {
        Ok(vec![("homefellow".into(), self.guide.system.clone())])
    }

    async fn run(
        &self,
        _: &Turn,
        conversation: &Conversation,
        _: &Emitter,
    ) -> Result<OperationResult<Effect>> {
        let pending = pending_tool_requests(conversation.messages()).collect::<Vec<_>>();
        if pending.is_empty() {
            return not_applicable();
        }
        let remaining = self.guide.max_lookups - self.lookups.get();
        ensure!(pending.len() <= remaining, "Ask reached the lookup limit.");
        let calls = pending
            .iter()
            .map(|p| call_json(p))
            .collect::<Result<Vec<_>>>()?;
        let results: Results =
            host(&self.dispatch, json!({"calls":calls,"remaining":remaining})).await?;
        ensure!(
            results.messages.len() == pending.len() && results.drafts <= pending.len(),
            "Incomplete tool batch."
        );
        self.lookups.set(self.lookups.get() + pending.len());
        if results.drafts > 0 {
            self.drafted.set(true);
        }
        let mut message = Message::user();
        for (request, result) in pending.into_iter().zip(results.messages) {
            ensure!(request.id == result.tool_call_id, "Unexpected tool result.");
            let output = CallToolResult::success(vec![ContentBlock::text(result.content)]);
            message = message.with_tool_response(request.id.clone(), Ok(output));
        }
        applied([message.into()])
    }
}

struct Turn(Conversation);

impl MachineSession for Turn {
    fn id(&self) -> &str {
        "ask"
    }
    fn conversation(&self) -> Option<&Conversation> {
        Some(&self.0)
    }
}

struct Effect(Option<Box<Message>>);

impl From<Message> for Effect {
    fn from(message: Message) -> Self {
        Self(Some(Box::new(message)))
    }
}

impl InferenceEffect for Effect {
    // Actual prompt and generation timings come directly from Wllama.
    fn record_usage(_: ProviderUsage) -> Self {
        Self(None)
    }
}

impl MachineEffect for Effect {
    fn ensure_message_ids(&mut self) {
        if let Some(m) = self.0.take() {
            self.0 = Some(Box::new(m.with_generated_id_if_missing()));
        }
    }
}

async fn execute(
    guide: Guide,
    question: String,
    generate: Function,
    dispatch: Function,
) -> Result<String> {
    let max_calls = guide.max_calls;
    let browser = Arc::new(Browser {
        guide,
        generate,
        dispatch,
        rounds: Cell::new(0),
        lookups: Cell::new(0),
        drafted: Cell::new(false),
        failure: Cell::new(None),
    });
    let inference = InferenceRunner::new(browser.clone(), ModelConfig::new("homefellow-ask"));
    let machine = StateMachine::new(
        vec![
            Step::Operation(browser.clone()),
            Step::Inference(Arc::new(inference)),
        ],
        Default::default(),
    );
    let (tx, _) = tokio::sync::mpsc::unbounded_channel();
    let emit = Emitter::new(tx, Default::default());
    let mut turn = Turn(Conversation::new_unvalidated([
        Message::user().with_text(question)
    ]));
    // At most one inference and one pending-tool operation per model round.
    for _ in 0..max_calls.saturating_mul(2) {
        let result = machine.step(&turn, &emit).await?;
        // InferenceRunner can represent provider errors as assistant messages.
        // Never save those as answers or allow another call after an error.
        if let Some(error) = browser.failure.take() {
            return Err(error);
        }
        ensure!(
            result.applied_step.is_some(),
            "Ask couldn't finish that answer."
        );
        for Effect(message) in result.effects {
            if let Some(message) = message {
                turn.0.push(*message);
            }
        }
        if ends_turn(turn.0.messages()) {
            return Ok(turn.0.last().unwrap().as_concat_text());
        }
    }
    Err(anyhow!(
        "Ask reached the lookup limit. Try a more specific question."
    ))
}

#[wasm_bindgen(js_name = runTurn)]
pub async fn run_turn(
    guide: String,
    question: String,
    generate: Function,
    dispatch: Function,
) -> Result<String, JsError> {
    let guide = serde_json::from_str(&guide)?;
    execute(guide, question, generate, dispatch)
        .await
        .map_err(|e| JsError::new(&e.to_string()))
}
