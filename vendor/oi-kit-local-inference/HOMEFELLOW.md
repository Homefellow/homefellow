# Homefellow's patch to oi-kit-local-inference 0.1.0-alpha.15

Goose's local inference crate, from crates.io, with Homefellow changes, used through `[patch.crates-io]` in the
workspace's Cargo.toml. The manifest records Apache-2.0. The package
contains upstream files from `crates/oi-kit-local-inference` at
`bf074d6d114690de6cbe7edc925cb26efdf6f16a` in the
[Goose repository](https://github.com/aaif-goose/goose/tree/bf074d6d114690de6cbe7edc925cb26efdf6f16a/crates/oi-kit-local-inference).
See the [upstream license](https://github.com/aaif-goose/goose/blob/bf074d6d114690de6cbe7edc925cb26efdf6f16a/LICENSE).
The package and the enclosing directories at this revision contain no separate NOTICE file.
The crates.io archive for this version has SHA-256
`1db40e0c48b3ef2030975e56c001f1dd7d9a26a3e0429d3624a628e918bb7e7c`.
Use the root lockfile. The upstream archive’s `Cargo.lock` and
`.cargo_vcs_info.json` are omitted here.

The changed sources are `src/lib.rs`, `src/management.rs`, `src/model.rs`,
`src/llamacpp/mod.rs`, `src/llamacpp/inference_engine.rs` and
`src/llamacpp/inference_native_tools.rs`. New modules are `src/probe.rs`
and `src/llamacpp/prefix_cache.rs`. The remaining twenty upstream files
match the archive. This file records the differences and review requirements.

## Replacing the patch

Compare a proposed upstream package against the archived sources in a
disposable directory. Review the package terms and notices, refresh all
oi-kit pins together and check the lockfile. Test scripted turns, tool
argument order, cancellation, thinking limits and removal of previous
conversation state. Run `cargo test --locked -p homefellow-core --features agent --lib ask::`
and `cargo check --locked -p homefellow-ffi --no-default-features --features ask-local`.
Use the same local model and fixture on each supported backend to check
cold and warm output, timing reports, tool selection and the effect of
`forget_kept_prompts()`. The real model run needs the model file. Remove
the override only when the replacement covers those observed behaviors.

## Tool argument order

The tagged tool parser in the bundled llama.cpp expects required fields first. Qwen can send the items and
list before the operation. The model sees the complete schema and grammar. The streaming parser uses a second
copy of the schema with no ordering constraint. The core validates each proposed change before applying it.
The offline grocery request `riv-e12` exercises this path.

## What it adds

`src/probe.rs`, and calls to it marked `// Homefellow:` (and `crate::probe::` lines) in `src/lib.rs`,
`src/llamacpp/inference_engine.rs` and `src/llamacpp/inference_native_tools.rs`:

- **The stage a call is at**, for an app to show real progress: loading the model, reading the prompt (tokens done of
  total, per batch), thinking (tokens so far), writing (tokens so far). `probe::stage()`.
- **A report of each call**, from llama.cpp's own counters (`llama_perf_context`) and the context in use: whether the
  model was already loaded and how long loading took; memory available to the app before and after loading (iOS); GPU
  layers asked for, the model's layers, whether llama.cpp can offload to a GPU and which backend devices it has
  (Metal, CPU); threads, context and batch sizes; prompt tokens and how many were evaluated, prompt-evaluation time;
  tokens generated, split into thinking and visible, generation time and the time to the first token; and how the
  call ended (answer, tool call, token limit, error with its text). `probe::take_report()`.

- **llama.cpp's timings switched on**: `build_context_params` sets `with_no_perf(false)`; llama.cpp's default
  (`no_perf = true`) leaves `llama_perf_context` empty.
- **How long the backends took to start** (`backend_start_ms`): `LlamaBackend::init` and Metal's start, timed in
  `InferenceRuntime::get_or_init`. With `GGML_METAL_EMBED_LIBRARY` (llama-cpp-sys-2's build on Apple platforms), Metal
  compiles its shaders from source at this point: 6.6 to 7.1 s on the simulator.
- **llama.cpp's log**: in place of llama-cpp-2's route to tracing, `probe::capture_llama_logs` (still tracing every
  line) keeps the lines about the backend (Metal, GPU, offloaded layers, threads; at most 60, 200 characters each)
  for `probe::take_backend_lines()`, so a phone's log shows `offloaded N/25 layers to GPU` and Metal's own lines.
  These lines name the device and the model's layers, never the prompt.

- **A thinking budget** (`ModelSettings::thinking_budget`): tokens are counted while the model is still thinking; at
  the budget, `src/llamacpp/inference_native_tools.rs` closes the thinking for it once, with Qwen's own words for it
  ("Considering the limited time, I have to give the solution based on the thinking directly now.") and `</think>`,
  put into the context through a new `TokenAction::Inject` in `generation_loop`, and it goes on to its answer or tool
  call ("budget forcing"). The report says whether a call was capped.
- **What a call read, kept for the next** (`src/llamacpp/prefix_cache.rs`): llama.cpp's exact state at two points of
  a prompt (where the first `user` turn starts: the system prompt and tools; where the last `assistant` turn
  starts: the conversation so far), for the same model and context size: at most two system prompts' states and the latest
  conversation's, each kind dropping its oldest, so a conversation never pushes a system prompt out. Each is
  llama.cpp's sequence state (its cache and recurrent state, not the logits buffer): about 30 MB for BotPsy. A call restores the
  longest whose tokens begin its prompt and reads only the rest. A whole state rather than a trimmed cache, since
  Qwen3.5's recurrent layers can't be cut back to an earlier token. `forget_kept_prompts()` lets them go;
  `HOMEFELLOW_NO_PREFIX_CACHE` turns it off for measuring. The report gives the tokens reused.

The report contains counts and timings. Prompt state is held separately
in the in-memory prefix cache described above.

## Upstream

What to send: an optional observer in `LocalInferenceProvider` (or progress events on the stream) carrying the same
stage and per-call report, so an app can show progress and measure on the device without a fork. llama.cpp already
keeps these counters; the crate only has to pass them on. With it: `no_perf(false)` whenever the observer is set, and
a hook for llama.cpp's log beside `send_logs_to_tracing`. The thinking budget and the kept prompt states are general
(llama.cpp's server has both, as `reasoning-budget` and slot save and restore) and would suit the crate as settings.
