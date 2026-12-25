# Homefellow Family AI Benchmark

The public suite uses fictional households to check grounded answers,
privacy and proposed changes with the Rust store. The [current Ask policy](architecture.md#ask)
distinguishes eight lookups from five proposal tools. Benchmark tasks
grade proposals. A score does not authorize a real change or test a family’s
review settings.

## Loading the locked examples

Run `cargo run --locked -p homefellow-core --bin hf-bench -- validate bench/suites/v1.0`.
The `hf-bench` binary owns the fixture builder and graders. Run
`cargo test --locked -p homefellow-core --bin hf-bench` to exercise them.
The Python wrapper uses Cargo’s executable report for the active workspace,
target and features. A newer binary left by a separate worktree
cannot satisfy the check just by its timestamp.

The validation command builds the examples through the real store without a model. The locked
fixture format predates some named fields. A nonempty custom value whose
name exactly matches a built-in text detail on that entity uses the typed
setter. For example, the Honda’s tire size keeps the original author in
`details/tire_size`. Parking remains a custom field. Both paths use normal
validation and keep the original suite data and content hash. Each fixture
owns a fresh, randomly named temporary directory. SQLite uses normal store
settings. Family Screen probes restrict private reads for the entire proposal
or turn, including errors, without changing device settings.

## Architecture (Data Decoupled from Engine & UI)

- **`bench/suites/<suite-id>/`** — Plain, versioned JSON data:
  - `manifest.json` — suite ID, status (`draft` / `locked`), default `today`, difficulty tiers (`easy`, `medium`, `hard`), and categories.
  - `households/*.json` — simulated families (entities, field history edits, provider links, 12-month calendars, to-dos, chores & rewards, shared/private lists, notes, and address book contacts) loaded through `crates/core`'s normal `Store` write APIs into real temporary SQLite databases (zero mocked tool responses).
  - `questions.json` — questions, difficulty tier, category, optional `asking` persona (`family_screen` or member key), follow-up links, `expected_answer`, outcome rubrics (`must_contain_all`, `must_not_contain`, `expected_proposals`), `why` notes, and `review_status`.
- **`crates/core/src/bin/hf-bench/`** — Real Rust core loader, SQLite fixture builder, tool prober (`probe`), deterministic hard-gate grader (write proposals, zero-write safety, privacy leak checks), hybrid LLM-as-a-Judge grader (`run` / `regrade`), and trace exporter.
- **`bench/submissions/*.json`** — Pull-request submission manifests pinning an HTTPS `.gguf` URL, 64-char SHA-256, track (`stock` or `open`), and hardware tier.
- **Local reports** in `bench/results/` can contain full transcripts.
  The optional export is under `bench/output/`. Both directories are ignored.

## Reading a recorded result

Start with the suite ID and digest. Check the run’s own harness digest,
track, model revision, quantization, grading method and hardware before
comparing scores. The historical results used an earlier harness. Even
when the questions are unchanged, a new tool schema or different guidance
can change the outcome. A verification flag describes the recorded run.

The grader checks structured proposals, privacy constraints and unwanted
writes. Some runs also used a semantic judge. Scores from a separate
held-out evaluation are aggregates. Neither those examples nor the
operator’s judging environment are part of a local checkout. A local run
can exercise the public tasks without reproducing that assessment.

For an example, inspect one task in [questions.json](../bench/suites/v1.0/questions.json),
find its ID in the result and compare the proposed fields with the rubric.
Read the tool calls alongside the final answer. A fluent answer can be
wrong about what was proposed. For changes to the harness, compare two
fresh runs with the same inputs and report the settings and failures.

## Contributing

See [local runs and submission validation](../bench/README.md).
Keep real household data, model weights, private examples and credentials
out of reports. Review source permissions and transcripts before adding
results to a public record. Scores, model identity and transcripts need to agree.
