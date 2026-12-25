//! The model behind one small interface ([`Model`]) with two implementations: a model at an address (an
//! OpenAI-compatible endpoint, whose own tool-call parsing is relied on) and a small model on the device through
//! the library's local inference (llama.cpp), loading a file from a folder the app gives.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use async_trait::async_trait;
use oi_kit_providers::base::Provider;
use oi_kit_providers::errors::ProviderError;
use oi_kit_providers::model::ModelConfig;
use serde_json::json;

use super::setting::ModelSetting;
#[cfg(any(target_os = "ios", feature = "local-model"))]
use super::setting::ON_DEVICE_CONTEXT;
use super::AskError;

/// The most tokens one answer may take: room for a list of two weeks' events, within the context's budget.
pub(super) const MAX_ANSWER_TOKENS: i32 = 1024;
/// The longest a call to a model at an address may take: a server that goes silent is given up on here.
const ADDRESS_DEADLINE: Duration = Duration::from_secs(90);
/// The longest a call to the model on the device may take, loading it the first time included.
#[cfg(any(target_os = "ios", feature = "local-model"))]
const DEVICE_DEADLINE: Duration = Duration::from_secs(300);

impl ModelSetting {
    /// The model to call. The file on the device must be in `models` and be there.
    pub(super) fn model(&self, models: Option<&Path>) -> Result<Arc<dyn Model>, AskError> {
        match self.clone().checked()? {
            ModelSetting::Address { url, model } => Ok(Arc::new(AtAddress { url, model })),
            ModelSetting::OnDevice { file, thinking } => {
                let path = models.ok_or(AskError::NoModel)?.join(file);
                if !path.is_file() {
                    return Err(AskError::NoModel);
                }
                on_device(path, thinking)
            }
        }
    }
}

/// Context window bytes for non-mobile remote / Home Node / API endpoints (~32K tokens).
pub const REMOTE_CONTEXT_BYTES: usize = 128_000;
/// Context window bytes for desktop Mac local GGUFs >= 4 GB (~12K tokens).
pub const DESKTOP_CONTEXT_BYTES: usize = 48_000;
/// Context window bytes for phone-class local GGUFs < 4 GB (~6K tokens).
pub const PHONE_CONTEXT_BYTES: usize = 24_000;
/// Default visible output token cap per call for on-device models.
pub const DEFAULT_VISIBLE_TOKENS: usize = 512;
/// Default thinking token cap per call for `Thinking::Short`.
pub const SHORT_THINKING_TOKENS: usize = 128;

/// A model Ask can call.
#[async_trait]
pub(super) trait Model: Send + Sync {
    /// The library's provider for it.
    async fn provider(&self) -> Result<Arc<dyn Provider>, AskError>;
    /// The library's settings for one call.
    fn config(&self) -> ModelConfig;
    /// What a failed call means, by kind.
    fn failure(&self, e: &ProviderError) -> AskError;
    /// The longest one call may take.
    fn deadline(&self) -> Duration {
        ADDRESS_DEADLINE
    }
    /// The most tokens one answer may take, as asked of the model.
    fn max_answer_tokens(&self) -> i32 {
        MAX_ANSWER_TOKENS
    }
    /// How many bytes of conversation + guidance + tools this model comfortably fits in context.
    fn context_bytes(&self) -> usize {
        REMOTE_CONTEXT_BYTES
    }
    /// Whether what the model reads is kept between calls, so reading the guidance ahead of a question helps. A
    /// server at an address keeps it (Ollama, llama.cpp's server), and so does the model on the device (the library
    /// keeps the state where the guidance and tools end).
    fn keeps_what_it_read(&self) -> bool {
        true
    }
    /// Its name for the log: the model's name at an address, the file's on the device.
    fn name(&self) -> String;
    /// Whether it runs on this device.
    fn on_device(&self) -> bool {
        false
    }
    /// The model file's size, on the device.
    fn file_bytes(&self) -> Option<u64> {
        None
    }
}

/// Optional process-local Bearer token used ONLY by `hf-bench run --api-key-env` for frontier
/// calibration runs against cloud OpenAI-compatible gateways. Never set or persisted by the app.
static BENCH_API_KEY: OnceLock<Mutex<Option<String>>> = OnceLock::new();

/// Sets or clears the process-local Bearer token for benchmark runs against hosted OpenAI-compatible APIs.
pub fn set_bench_api_key(key: Option<String>) {
    let lock = BENCH_API_KEY.get_or_init(|| Mutex::new(None));
    *lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = key.filter(|k| !k.trim().is_empty());
}

fn bench_api_key() -> Option<String> {
    BENCH_API_KEY.get().and_then(|l| {
        l.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    })
}

/// Optional process-local thinking mode override for `AtAddress` benchmark runs.
static BENCH_ADDRESS_THINKING: OnceLock<Mutex<Option<super::setting::Thinking>>> = OnceLock::new();
/// Optional process-local thinking token budget override for `AtAddress` benchmark runs.
static BENCH_ADDRESS_THINKING_BUDGET: OnceLock<Mutex<Option<usize>>> = OnceLock::new();
/// Optional process-local visible-token cap override for `AtAddress` benchmark runs.
static BENCH_ADDRESS_VISIBLE_LIMIT: OnceLock<Mutex<Option<usize>>> = OnceLock::new();
/// Optional process-local context byte cap override for `hf-bench` tier simulation (applies to both
/// `AtAddress` and `OnDevice` when set).
static BENCH_CONTEXT_BYTES: OnceLock<Mutex<Option<usize>>> = OnceLock::new();

fn bench_address_thinking() -> Option<super::setting::Thinking> {
    BENCH_ADDRESS_THINKING
        .get()
        .and_then(|l| *l.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

fn bench_address_thinking_budget() -> Option<usize> {
    BENCH_ADDRESS_THINKING_BUDGET
        .get()
        .and_then(|l| *l.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

fn bench_address_visible_limit() -> Option<usize> {
    BENCH_ADDRESS_VISIBLE_LIMIT
        .get()
        .and_then(|l| *l.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

fn bench_context_bytes() -> Option<usize> {
    BENCH_CONTEXT_BYTES
        .get()
        .and_then(|l| *l.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

/// Sets process-local runtime thinking / budget / visible-token / context-byte parameters for `hf-bench` ablations.
pub fn set_bench_runtime_params(
    thinking: Option<super::setting::Thinking>,
    thinking_budget: Option<usize>,
    visible_limit: Option<usize>,
    context_bytes: Option<usize>,
) {
    let lock = BENCH_ADDRESS_THINKING.get_or_init(|| Mutex::new(None));
    *lock
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = thinking;
    *BENCH_ADDRESS_THINKING_BUDGET
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = thinking_budget;
    *BENCH_ADDRESS_VISIBLE_LIMIT
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = visible_limit;
    *BENCH_CONTEXT_BYTES
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = context_bytes;

    #[cfg(any(target_os = "ios", feature = "local-model"))]
    {
        use super::setting::Thinking;
        let on_override = match thinking {
            Some(Thinking::Off) => Some(false),
            Some(Thinking::Short | Thinking::Full) => Some(true),
            None => None,
        };
        let budget_override = match (thinking, thinking_budget) {
            (Some(Thinking::Short), b) => Some(Some(b.unwrap_or(SHORT_THINKING_TOKENS))),
            (Some(Thinking::Full), _) => Some(None),
            (Some(Thinking::Off), _) => None,
            (None, Some(b)) => Some(Some(b)),
            (None, None) => None,
        };
        *device::THINKING_OVERRIDE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = on_override;
        *device::THINKING_BUDGET_OVERRIDE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = budget_override;
        *device::VISIBLE_LIMIT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Some(visible_limit.unwrap_or(DEFAULT_VISIBLE_TOKENS));
    }
    #[cfg(not(any(target_os = "ios", feature = "local-model")))]
    {
        let _ = (thinking_budget, visible_limit);
    }
}

/// Sets the on-device GGUF sampling seed for multi-trial benchmark runs (`hf-bench run --trials N`).
pub fn set_bench_seed(seed: u32) {
    #[cfg(any(target_os = "ios", feature = "local-model"))]
    {
        device::SEED_OVERRIDE.store(seed, std::sync::atomic::Ordering::Relaxed);
    }
    #[cfg(not(any(target_os = "ios", feature = "local-model")))]
    {
        let _ = seed;
    }
}

/// A model at an address.
struct AtAddress {
    url: String,
    model: String,
}

#[async_trait]
impl Model for AtAddress {
    async fn provider(&self) -> Result<Arc<dyn Provider>, AskError> {
        use oi_kit_providers::api_client::{ApiClient, AuthMethod};
        use oi_kit_providers::openai_compatible::OpenAiCompatibleProvider;
        let auth = match bench_api_key() {
            Some(token) => AuthMethod::BearerToken(token),
            None => AuthMethod::NoAuth,
        };
        let client = ApiClient::new_with_tls(self.url.clone(), auth, None)
            .map_err(|_| AskError::BadAddress)?;
        Ok(Arc::new(OpenAiCompatibleProvider::new(
            "homefellow".into(),
            client,
            String::new(),
        )))
    }

    fn config(&self) -> ModelConfig {
        use super::setting::Thinking;
        let thinking = bench_address_thinking();
        let max_tok = self.max_answer_tokens();
        let base = ModelConfig::new(&self.model)
            .with_temperature(Some(0.2))
            .with_max_tokens(Some(max_tok));
        // Cloud OpenAI-compatible APIs (when benchmark Bearer auth is active) often reject Ollama/llama.cpp
        // extensions like `keep_alive` or `chat_template_kwargs`, so keep requests strictly standard there.
        if bench_api_key().is_some() {
            if let Some(t) = thinking {
                let reasoning = match (t, bench_address_thinking_budget()) {
                    (Thinking::Short, Some(budget)) => json!({ "max_tokens": budget }),
                    (Thinking::Off, _) => json!({ "effort": "none" }),
                    (Thinking::Short, None) => json!({ "effort": "low" }),
                    (Thinking::Full, _) => json!({ "effort": "high" }),
                };
                let params = HashMap::from([("reasoning".to_owned(), reasoning)]);
                return base.with_merged_request_params(params);
            }
            return base;
        }
        let (enable, effort) = match thinking {
            Some(Thinking::Short) => (true, "low"),
            Some(Thinking::Full) => (true, "high"),
            _ => (false, "none"),
        };
        // Thinking level, asked for in the two ways common servers read: llama.cpp's/vLLM's/tensorfold's
        // template switch, and reasoning_effort. A server ignores what it doesn't know.
        // And: keep the model loaded for a while between questions.
        let params = HashMap::from([
            (
                "chat_template_kwargs".to_owned(),
                json!({ "enable_thinking": enable }),
            ),
            ("reasoning_effort".to_owned(), json!(effort)),
            ("keep_alive".to_owned(), json!("15m")),
        ]);
        base.with_merged_request_params(params)
    }

    fn max_answer_tokens(&self) -> i32 {
        use super::setting::Thinking;
        let vis = bench_address_visible_limit()
            .and_then(|v| i32::try_from(v).ok())
            .filter(|&v| v > 0);
        match bench_address_thinking() {
            Some(Thinking::Short) => match (vis, bench_address_thinking_budget()) {
                (Some(v), Some(b)) => v.saturating_add(i32::try_from(b).unwrap_or(512)),
                _ => 2048,
            },
            Some(Thinking::Full) => 4096,
            _ => vis.unwrap_or(MAX_ANSWER_TOKENS),
        }
    }

    fn context_bytes(&self) -> usize {
        bench_context_bytes().unwrap_or(REMOTE_CONTEXT_BYTES)
    }

    fn failure(&self, e: &ProviderError) -> AskError {
        match e {
            ProviderError::NetworkError(_) => AskError::Unreachable,
            _ => AskError::ModelFailed,
        }
    }

    fn name(&self) -> String {
        self.model.clone()
    }
}

/// Thinking on or off for every model on the device (None: as each model ships), for the speed check. Without a
/// model on the device in this build, nothing to switch.
pub(super) fn set_thinking(on: Option<bool>) {
    #[cfg(any(target_os = "ios", feature = "local-model"))]
    {
        *device::THINKING_OVERRIDE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = on;
    }
    #[cfg(not(any(target_os = "ios", feature = "local-model")))]
    let _ = on;
}

#[cfg(any(target_os = "ios", feature = "local-model"))]
fn on_device(
    path: PathBuf,
    thinking: Option<super::setting::Thinking>,
) -> Result<Arc<dyn Model>, AskError> {
    Ok(Arc::new(device::OnDevice { path, thinking }))
}

#[cfg(not(any(target_os = "ios", feature = "local-model")))]
fn on_device(
    _path: PathBuf,
    _thinking: Option<super::setting::Thinking>,
) -> Result<Arc<dyn Model>, AskError> {
    // Built without llama.cpp (the workspace's tests): there's no model on the device to load.
    Err(AskError::ModelBroken)
}

#[cfg(any(target_os = "ios", feature = "local-model"))]
pub(super) mod device {
    use std::path::PathBuf;
    use std::sync::Arc;

    use async_trait::async_trait;
    use oi_kit_providers::base::Provider;
    use oi_kit_providers::errors::ProviderError;
    use oi_kit_providers::local_inference::config_resolver;
    use oi_kit_providers::local_inference::model::{
        ModelSettings, SamplingConfig, ToolCallingMode,
    };
    use oi_kit_providers::local_inference::LocalInferenceProvider;
    use oi_kit_providers::model::ModelConfig;

    use super::{AskError, Model, DEVICE_DEADLINE, MAX_ANSWER_TOKENS, ON_DEVICE_CONTEXT};
    use crate::ask::setting::Thinking;

    /// The library's provider, kept between calls: it holds the library's runtime, and with it the model loaded, which
    /// the library drops (and loads again for the next call) once the last provider goes. Released when iOS warns of
    /// low memory or the app goes to the background; the next call loads it again.
    static KEPT: tokio::sync::Mutex<Option<Arc<dyn Provider>>> =
        tokio::sync::Mutex::const_new(None);

    /// Lets the model on the device go, once no call is using it.
    pub(in crate::ask) fn release() {
        oi_kit_providers::local_inference::forget_kept_prompts();
        if let Ok(mut kept) = KEPT.try_lock() {
            *kept = None;
        } else {
            // Being taken or given out this moment: try again off this thread.
            std::thread::spawn(|| *KEPT.blocking_lock() = None);
        }
    }

    /// The small model on the device, and how much it's to think (None: as shipped).
    pub(super) struct OnDevice {
        pub path: PathBuf,
        pub thinking: Option<Thinking>,
    }

    /// How much a model that can think does, when nobody has chosen.
    pub(in crate::ask) const DEFAULT_THINKING: Thinking = Thinking::Short;
    /// The most thinking tokens a call may write, thinking "short".
    pub(in crate::ask) const SHORT_THINKING: usize = super::SHORT_THINKING_TOKENS;
    /// The choice for the calls being made: the library reads its settings through one hook for the whole process,
    /// given only the model's file, so the call's provider sets it first.
    static CHOSEN: std::sync::Mutex<Option<Thinking>> = std::sync::Mutex::new(None);
    /// Tokens a model that thinks may write in one call, its thinking included.
    const THINKING_TOKENS: i32 = 3072;
    /// The context of a model that thinks: room for its thinking beside the guidance and the lookups.
    const THINKING_CONTEXT: u32 = 8192;

    /// Turns thinking on or off for every model on the device, for comparing the two: the check, and the speed check.
    pub(in crate::ask) static THINKING_OVERRIDE: std::sync::Mutex<Option<bool>> =
        std::sync::Mutex::new(None);

    /// The most thinking tokens a call may write (None: as the model likes, up to the answer's limit); for measuring.
    pub(in crate::ask) static THINKING_BUDGET_OVERRIDE: std::sync::Mutex<Option<Option<usize>>> =
        std::sync::Mutex::new(None);

    /// The sampling seed, for measuring the same settings more than once (as shipped: 7).
    pub(in crate::ask) static SEED_OVERRIDE: std::sync::atomic::AtomicU32 =
        std::sync::atomic::AtomicU32::new(7);

    fn seed() -> Option<u32> {
        Some(SEED_OVERRIDE.load(std::sync::atomic::Ordering::Relaxed))
    }

    /// Use Qwen's non-thinking sampling settings by default. Benchmarks can
    /// switch them off to compare the alternative sampler.
    pub(in crate::ask) static QWEN_NON_THINKING: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(true);

    /// The most tokens a call on the device may write after its thinking (None: up to the call's own limit). A
    /// look-up answer needs well under it; past it, the model was thinking aloud after its thinking was closed, and
    /// the call is cut off and asked for once more.
    pub(in crate::ask) const DEFAULT_VISIBLE: usize = super::DEFAULT_VISIBLE_TOKENS;
    pub(in crate::ask) static VISIBLE_LIMIT: std::sync::Mutex<Option<usize>> =
        std::sync::Mutex::new(Some(DEFAULT_VISIBLE));

    /// The most tokens a call to the model in a file may write, its thinking included: the thinking cap and the
    /// visible limit when both are set; else as before.
    pub(in crate::ask) fn call_tokens(model: &str) -> i32 {
        let visible = *VISIBLE_LIMIT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match (level(model), visible) {
            ((true, Some(cap)), Some(v)) => i32::try_from(cap + v).unwrap_or(THINKING_TOKENS),
            ((true, _), _) => THINKING_TOKENS,
            ((false, _), Some(v)) => i32::try_from(v).unwrap_or(MAX_ANSWER_TOKENS),
            ((false, _), None) => MAX_ANSWER_TOKENS,
        }
    }

    pub use crate::ask::catalog::can_think;

    /// Whether the model in a file thinks on this call, and the most thinking tokens it may write: from the overrides
    /// used for measuring, else the choice on this device, else the default.
    pub(in crate::ask) fn level(model: &str) -> (bool, Option<usize>) {
        let on = *THINKING_OVERRIDE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let budget = *THINKING_BUDGET_OVERRIDE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match (on, budget) {
            (Some(false), _) => return (false, None),
            (Some(true), b) => return (true, b.flatten()),
            (None, Some(b)) if can_think(model) => return (true, b),
            _ => {}
        }
        if !can_think(model) {
            return (false, None);
        }
        match CHOSEN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .unwrap_or(DEFAULT_THINKING)
        {
            Thinking::Off => (false, None),
            Thinking::Short => (true, Some(SHORT_THINKING)),
            Thinking::Full => (true, None),
        }
    }

    pub(in crate::ask) fn thinks(model: &str) -> bool {
        level(model).0
    }

    /// Ask's settings for a model on the device: a short context, the model's own tool-call format only (the
    /// library's fallback prompts for shell commands, which is no use for lookups), and a low temperature; thinking
    /// off, except for a model trained to think, which gets the room and the sampling its publisher gives. The
    /// library keeps the thinking apart from the answer. A simulator has no graphics acceleration for it, so it runs
    /// on the processor there.
    fn settings(model: &str) -> anyhow::Result<Option<ModelSettings>> {
        let thinking = thinks(model);
        let tokens = call_tokens(model);
        let (context, sampling, presence) = if thinking {
            (
                THINKING_CONTEXT,
                SamplingConfig::Temperature {
                    temperature: 0.3,
                    top_k: 20,
                    top_p: 0.95,
                    min_p: 0.0,
                    seed: seed(),
                },
                1.5,
            )
        } else if QWEN_NON_THINKING.load(std::sync::atomic::Ordering::Relaxed) {
            (
                ON_DEVICE_CONTEXT,
                SamplingConfig::Temperature {
                    temperature: 0.7,
                    top_k: 20,
                    top_p: 0.8,
                    min_p: 0.0,
                    seed: seed(),
                },
                1.5,
            )
        } else {
            (
                ON_DEVICE_CONTEXT,
                SamplingConfig::Temperature {
                    temperature: 0.2,
                    top_k: 40,
                    top_p: 0.9,
                    min_p: 0.05,
                    seed: seed(),
                },
                0.0,
            )
        };
        Ok(Some(ModelSettings {
            context_size: Some(context),
            max_output_tokens: Some(tokens as usize),
            enable_thinking: thinking,
            tool_calling: ToolCallingMode::ForceNative,
            sampling,
            presence_penalty: presence,
            n_gpu_layers: if cfg!(target_abi = "sim") {
                Some(0)
            } else {
                None
            },
            thinking_budget: level(model).1,
            ..ModelSettings::default()
        }))
    }

    #[async_trait]
    impl Model for OnDevice {
        async fn provider(&self) -> Result<Arc<dyn Provider>, AskError> {
            // The library reads its settings through one process-wide hook; setting it again is a no-op.
            config_resolver::set_model_settings_resolver(settings);
            *CHOSEN
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = self.thinking;
            let mut kept = KEPT.lock().await;
            if let Some(p) = kept.as_ref() {
                return Ok(p.clone());
            }
            let p: Arc<dyn Provider> = Arc::new(
                LocalInferenceProvider::from_env()
                    .await
                    .map_err(|_| AskError::ModelBroken)?,
            );
            *kept = Some(p.clone());
            Ok(p)
        }

        fn config(&self) -> ModelConfig {
            // The library takes a GGUF file's path as the model's name.
            let name = self.path.to_string_lossy().into_owned();
            let temperature = if thinks(&name) { 0.3 } else { 0.2 };
            ModelConfig::new(name)
                .with_temperature(Some(temperature))
                .with_max_tokens(Some(self.max_answer_tokens()))
        }

        fn max_answer_tokens(&self) -> i32 {
            call_tokens(&self.path.to_string_lossy())
        }

        fn context_bytes(&self) -> usize {
            if let Some(bytes) = super::bench_context_bytes() {
                return bytes;
            }
            if self.file_bytes().is_some_and(|b| b >= 4_000_000_000) {
                super::DESKTOP_CONTEXT_BYTES
            } else {
                super::PHONE_CONTEXT_BYTES
            }
        }

        fn failure(&self, _e: &ProviderError) -> AskError {
            AskError::ModelBroken
        }

        fn deadline(&self) -> std::time::Duration {
            DEVICE_DEADLINE
        }

        fn name(&self) -> String {
            self.path
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default()
        }

        fn on_device(&self) -> bool {
            true
        }

        fn file_bytes(&self) -> Option<u64> {
            std::fs::metadata(&self.path).ok().map(|m| m.len())
        }
    }
}

#[cfg(all(test, any(target_os = "ios", feature = "local-model")))]
mod tests {
    use super::device::{
        call_tokens, level, OnDevice, DEFAULT_THINKING, DEFAULT_VISIBLE, SHORT_THINKING,
    };
    use crate::ask::setting::Thinking;

    #[tokio::test]
    async fn the_choice_on_this_device_sets_every_calls_thinking_and_only_for_a_model_that_can() {
        assert_eq!(DEFAULT_THINKING, Thinking::Short);
        let botpsy = "/m/botpsy-0.8b-q4_k_m-imat.gguf";
        let qwen = "/m/Qwen3.5-2B-Q4_K_M.gguf";
        for (chosen, want) in [
            (None, (true, Some(SHORT_THINKING))),
            (Some(Thinking::Off), (false, None)),
            (Some(Thinking::Short), (true, Some(SHORT_THINKING))),
            (Some(Thinking::Full), (true, None)),
        ] {
            let m = OnDevice {
                path: botpsy.into(),
                thinking: chosen,
            };
            let _ = super::Model::provider(&m).await;
            assert_eq!(level(botpsy), want, "{chosen:?}");
            assert_eq!(
                level(qwen),
                (false, None),
                "a Qwen model isn't asked to think"
            );
            // What a call may write: the thinking cap and the visible limit; thinking freely, the old room for it.
            let want = match want {
                (true, Some(cap)) => cap + DEFAULT_VISIBLE,
                (true, None) => 3072,
                (false, _) => DEFAULT_VISIBLE,
            };
            assert_eq!(
                call_tokens(botpsy),
                i32::try_from(want).unwrap(),
                "{chosen:?}"
            );
            assert_eq!(call_tokens(qwen), i32::try_from(DEFAULT_VISIBLE).unwrap());
        }
    }
}
