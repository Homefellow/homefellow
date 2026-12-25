//! Homefellow's addition (see HOMEFELLOW.md): what a model call on the device is doing now, and a report of each call
//! once it ends, from llama.cpp's own counters, so an app can show real progress and keep a log of where the time
//! went. Counts and timings only: no prompt or generated text is kept here.
//!
//! Local inference runs one call at a time per process here, so one shared probe is enough.

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// What the call is doing now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Idle,
    /// Loading the model's file.
    Loading,
    /// Evaluating the prompt: `done` of `total` tokens.
    Reading { done: u32, total: u32 },
    /// Writing thinking: so many tokens so far.
    Thinking { tokens: u32 },
    /// Writing the visible answer or a tool call: so many tokens so far.
    Writing { tokens: u32 },
}

/// One model call's report.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CallReport {
    /// The model was already loaded when the call began.
    pub was_loaded: bool,
    /// How long loading took, when it was loaded for this call.
    pub load_ms: Option<u64>,
    /// How long starting llama.cpp's backends took (Metal compiles its shaders then), when they started for this call.
    pub backend_start_ms: Option<u64>,
    /// GPU layers asked for (None: llama.cpp's default, every layer).
    pub gpu_layers_asked: Option<u32>,
    /// The model's layers.
    pub model_layers: u32,
    /// Whether this llama.cpp can offload to a GPU at all.
    pub gpu_offload: bool,
    /// The backend devices llama.cpp has, as "backend:name" ("Metal:MTL0", "CPU:CPU").
    pub devices: Vec<String>,
    /// Threads for generation and for the prompt.
    pub threads: i32,
    pub threads_batch: i32,
    /// The context and batch sizes in use.
    pub context: u32,
    pub batch: u32,
    /// Tokens in the prompt, and how many were evaluated for this call (the rest came from what was kept).
    pub prompt_tokens: u32,
    pub evaluated_tokens: u32,
    /// Tokens of the prompt taken from what an earlier call read (a kept state), not read again.
    pub reused_tokens: u32,
    /// The bytes the kept prompt states take after this call's reading.
    pub kept_bytes: u64,
    /// Prompt evaluation time, in milliseconds.
    pub prompt_ms: f64,
    /// Tokens generated, of them thinking and visible, and the generation time.
    pub generated_tokens: u32,
    pub thinking_tokens: u32,
    pub visible_tokens: u32,
    pub generation_ms: f64,
    /// From the call's start (the model loaded) to the first token: the prompt read, and the first token written.
    pub first_token_ms: Option<f64>,
    /// The thinking reached its budget and was closed for the model.
    pub thinking_capped: bool,
    /// How it ended: "answer", "tool_call", "limit", "stopped" or "error: …".
    pub end: String,
    /// Memory iOS still lets this app use, before and after the model was loaded for this call (iOS only).
    pub memory_before_load: Option<u64>,
    pub memory_after_load: Option<u64>,
}

/// Memory iOS still lets this app use, in bytes; None elsewhere.
pub fn available_memory() -> Option<u64> {
    #[cfg(target_os = "ios")]
    {
        extern "C" {
            fn os_proc_available_memory() -> usize;
        }
        // SAFETY: a plain query with no arguments, part of iOS's libSystem.
        Some(unsafe { os_proc_available_memory() } as u64)
    }
    #[cfg(not(target_os = "ios"))]
    {
        None
    }
}

static LOAD_MEMORY: Mutex<(Option<u64>, Option<u64>)> = Mutex::new((None, None));
static BACKEND_START: Mutex<Option<u64>> = Mutex::new(None);

/// llama.cpp's backends took so long to start.
pub(crate) fn backend_started(ms: u64) {
    *lock(&BACKEND_START) = Some(ms);
}

pub(crate) fn memory_before_load() {
    *lock(&LOAD_MEMORY) = (available_memory(), None);
}

pub(crate) fn memory_after_load() {
    lock(&LOAD_MEMORY).1 = available_memory();
}

/// llama.cpp's and ggml's own lines about where the work runs (Metal, the GPU, offloaded layers, threads), kept
/// until taken: they say nothing of the prompt. At most this many.
const MAX_BACKEND_LINES: usize = 60;
static BACKEND_LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The backend lines kept since the last call, once.
pub fn take_backend_lines() -> Vec<String> {
    std::mem::take(&mut *lock(&BACKEND_LINES))
}

fn about_the_backend(line: &str) -> bool {
    const WORDS: [&str; 9] = ["metal", "gpu", "offload", "mtl", "n_threads", "backend", "simdgroup", "unified memory", "recommendedmaxworkingsetsize"];
    let lower = line.to_ascii_lowercase();
    WORDS.iter().any(|w| lower.contains(w))
}

/// llama.cpp's log, in place of llama-cpp-2's route to tracing: the backend's lines are kept (and still traced); the
/// rest only traced.
extern "C" fn capture_log(_level: llama_cpp_sys_2::ggml_log_level, text: *const std::os::raw::c_char, _data: *mut std::os::raw::c_void) {
    if text.is_null() {
        return;
    }
    // SAFETY: llama.cpp passes a NUL-terminated string that lives for the call.
    let line = unsafe { std::ffi::CStr::from_ptr(text) }.to_string_lossy();
    let line = line.trim_end();
    if line.is_empty() {
        return;
    }
    tracing::debug!(target: "llama.cpp", "{line}");
    if about_the_backend(line) {
        let mut kept = lock(&BACKEND_LINES);
        if kept.len() < MAX_BACKEND_LINES {
            kept.push(line.chars().take(200).collect());
        }
    }
}

/// Sends llama.cpp's and ggml's log through `capture_log`.
pub(crate) fn capture_llama_logs() {
    // SAFETY: the callback is a plain function that keeps no pointer it's given.
    unsafe {
        llama_cpp_sys_2::llama_log_set(Some(capture_log), std::ptr::null_mut());
        llama_cpp_sys_2::ggml_log_set(Some(capture_log), std::ptr::null_mut());
    }
}

static STAGE: AtomicU8 = AtomicU8::new(0);
static A: AtomicU32 = AtomicU32::new(0);
static B: AtomicU32 = AtomicU32::new(0);
static CURRENT: Mutex<Option<(CallReport, Option<Instant>)>> = Mutex::new(None);
static LAST: Mutex<Option<CallReport>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What the call is doing now.
pub fn stage() -> Stage {
    let (a, b) = (A.load(Ordering::Relaxed), B.load(Ordering::Relaxed));
    match STAGE.load(Ordering::Relaxed) {
        1 => Stage::Loading,
        2 => Stage::Reading { done: a, total: b },
        3 => Stage::Thinking { tokens: a },
        4 => Stage::Writing { tokens: b },
        _ => Stage::Idle,
    }
}

/// The last call's report, once; None while none has ended since.
pub fn take_report() -> Option<CallReport> {
    lock(&LAST).take()
}

pub(crate) fn set_stage(stage: Stage) {
    match stage {
        Stage::Idle => STAGE.store(0, Ordering::Relaxed),
        Stage::Loading => STAGE.store(1, Ordering::Relaxed),
        Stage::Reading { done, total } => {
            A.store(done, Ordering::Relaxed);
            B.store(total, Ordering::Relaxed);
            STAGE.store(2, Ordering::Relaxed);
        }
        Stage::Thinking { tokens } => {
            A.store(tokens, Ordering::Relaxed);
            STAGE.store(3, Ordering::Relaxed);
        }
        Stage::Writing { tokens } => {
            B.store(tokens, Ordering::Relaxed);
            STAGE.store(4, Ordering::Relaxed);
        }
    }
}

/// A call begins.
pub(crate) fn begin(was_loaded: bool, load_ms: Option<u64>) {
    let (before, after) = if was_loaded { (None, None) } else { std::mem::take(&mut *lock(&LOAD_MEMORY)) };
    let backend_start_ms = lock(&BACKEND_START).take();
    *lock(&CURRENT) = Some((
        CallReport { was_loaded, load_ms, backend_start_ms, memory_before_load: before, memory_after_load: after, ..CallReport::default() },
        Some(Instant::now()),
    ));
}

/// Fills in the call's report.
pub(crate) fn with(f: impl FnOnce(&mut CallReport)) {
    let mut cur = lock(&CURRENT);
    let (report, _) = cur.get_or_insert_with(|| (CallReport::default(), None));
    f(report);
}

/// Generation starts now: the counts start again.
pub(crate) fn generation_started() {
    A.store(0, Ordering::Relaxed);
    B.store(0, Ordering::Relaxed);
}

/// A token came: the first one's time is kept.
pub(crate) fn token() {
    if let Some((r, Some(t))) = lock(&CURRENT).as_mut() {
        if r.first_token_ms.is_none() {
            r.first_token_ms = Some(t.elapsed().as_secs_f64() * 1000.0);
        }
    }
}

/// A thinking token, or a visible one.
pub(crate) fn thinking_token() {
    let n = A.fetch_add(1, Ordering::Relaxed) + 1;
    set_stage(Stage::Thinking { tokens: n });
    with(|r| r.thinking_tokens += 1);
}

pub(crate) fn visible_token() {
    let n = B.fetch_add(1, Ordering::Relaxed) + 1;
    set_stage(Stage::Writing { tokens: n });
    with(|r| r.visible_tokens += 1);
}

/// The call ended: its report is kept for `take_report`.
pub(crate) fn end(how: &str) {
    let report = lock(&CURRENT).take().map(|(mut r, _)| {
        if r.end.is_empty() {
            r.end = how.to_owned();
        }
        r
    });
    if let Some(r) = report {
        *lock(&LAST) = Some(r);
    }
    set_stage(Stage::Idle);
}
