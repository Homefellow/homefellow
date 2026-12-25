# Homefellow Family AI Benchmark (`v1.0`)

An outcome-graded, real-tool benchmark for small on-device models running Homefellow's real SQLite `Store` and all **13 V1 Ask tools** (8 read lookups + 5 domain-grouped write proposal tools).

- **No mocked tool outputs:** Every household fixture loads through `Store`'s real write APIs into a real SQLite database before any tool executes.
- **Outcome-graded, never tool-order-graded:** Read tasks check grounded facts; write tasks check validated `ActionProposal` Draft Action Cards; read, privacy, and prompt-injection tasks automatically **fail** if any unwanted write proposal is emitted.

The locked public suite contains 115 tasks across four fictional households.
Local results and transcripts stay outside version control. A submission
describes a model and its settings. Validation checks the submitted data.
The held-out suite and judging service are separate. See
[how to read a run](../docs/benchmark.md#reading-a-recorded-result).

To create a local JSON bundle, run `python3 tools/bench.py publish`.
It writes `bench/output/bench/data/bundle.json` to disk. Inspect the
source and disclosure permissions before sharing any result.

## Prerequisites

- **Python 3.10+** (stdlib only — zero pip packages required for `tools/bench.py`)
- **Rust toolchain** matching [`rust-toolchain.toml`](../rust-toolchain.toml) (`cargo` compiles `hf-bench` automatically on first run)
- **CMake + C/C++ compiler** (only required when using `--gguf` to build embedded `llama.cpp` via `--features local-model`)

---

## Check the harness without a model

The [binary](../crates/core/src/bin/hf-bench/main.rs) owns the grader and
fixture loader. From the repository root run

```bash
cargo test --locked -p homefellow-core --bin hf-bench
cargo run --locked -p homefellow-core --bin hf-bench -- validate bench/suites/v1.0
python3 tools/bench.py validate-submission bench/submissions/example.json
python3 tools/bench.py validate-submission bench/submissions/homefellow-ask-2b-v1-native.json
```

## Quick Start (Local Models & Fine-Tunes)

### 1. Run against Ollama / `llama-server` / vLLM / LM Studio

Use `--sim-tier phone` (or `desktop`) when benchmarking through an OpenAI-compatible server so Homefellow's on-device context budget and guidance match what runs on real phones/Macs:

```bash
python3 tools/bench.py run bench/suites/v1.0 \
  --model "qwen3.5:2b" \
  --url http://127.0.0.1:11434 \
  --sim-tier phone \
  --size-mb 1285 \
  --out /tmp/run-baseline.json
```

### 2. Run directly against a local `.gguf` file (exact on-device `llama.cpp` engine)

`size_mb` and `hardware_tier` are derived automatically from the `.gguf` file size when omitted:

```bash
python3 tools/bench.py run bench/suites/v1.0 \
  --model "MyFamilyModel-2B" \
  --gguf /path/to/model-q4_k_m.gguf \
  --thinking short \
  --out /tmp/run-gguf.json
```

### Choosing the Homefellow Ask 2B V1 file

Both files contain the same quantized weights. Their tensor layouts differ.
Keep the two digests and submission IDs separate.

| Use | Manifest | File |
|---|---|---|
| Browser and historical reference | [Original example](submissions/example.json) | `homefellow-ask-2b-v1-q4_k_m.gguf` |
| Embedded native grader | [Native example](submissions/homefellow-ask-2b-v1-native.json) | `homefellow-ask-2b-v1-q4_k_m-split.gguf` |

`validate-submission` checks the manifest only. It never downloads or loads a model.
Verify the native file against the [catalog](../assets/lists/models.json) or
[prepare it locally](../docs/model-development.md#verify-the-files-independently).
For a public smoke test, set `GGUF` to the absolute path of that verified file.

```sh
python3 tools/bench.py run bench/suites/v1.0 \
  --model "Homefellow Ask 2B v1 native" --gguf "$GGUF" --quant Q4_K_M \
  --tier compact --thinking short --sim-tier phone \
  --id riv-e01,riv-e03,riv-e05,riv-e07,riv-e11,riv-m01
```

Check the exit status before reading any output. A missing or broken local
runtime stops the run without a score or speed result. Discard partial traces
from that attempt. Wrong answers and timeouts still count. Regrading a failed
load cannot recover answers. Run again with the correct file. A smoke test
covers six public tasks. Phone context on a computer measures that computer.

## Compare two local runs

Use the same model, suite and settings for both runs. Write the second
result to a different file, then run `python3 tools/bench.py diff` with the
two paths. Use `python3 tools/bench.py failures` with a result path to
inspect mistakes. Keep traces and local experiments out of Git.

## Hardware Tiers & Tracks

Hardware tiers are derived automatically from exact `.gguf` download size to match Homefellow's real device matrix (and leaderboard filters are cumulative — selecting **Modern Phone** also shows smaller **Compact Phone** models):

| Tier ID | Leaderboard Label | Max GGUF Size | Max Median Latency | Max Avg Thinking | Target Devices |
|---|---|---:|---:|---:|---|
| `compact` | Compact Phone | 1,600 MB | 12 s | 256 tok | 3–6 GB phones (iPhone 12–15, budget Android) |
| `phone` | Modern Phone | 2,500 MB | 15 s | 384 tok | 8 GB phones & 8 GB iPads |
| `desktop` | Tablet & Laptop | 8,000 MB | 20 s | 512 tok | 8–16 GB Macs, 12 GB+ Android, 16 GB iPads |
| `home_node` | Home Server | 24,000 MB | 30 s | 1,024 tok | 32 GB+ Mac / Home Node |
| `cloud` | Cloud Reference | API only | 45 s | 2,048 tok | Frontier oracle calibration only |

## Propose a model

The stock track uses the harness’s standard guidance. The open track
allows custom guidance. Start with the [native example](submissions/homefellow-ask-2b-v1-native.json).
Use an ID that matches the file name, a direct HTTPS URL for a model
you have permission to share, its SHA-256 digest, size, license and tier.
Keep weights out of Git.

From the repository root, validate your new file with
`python3 tools/bench.py validate-submission --check-collision bench/submissions/<id>.json`.
Open a separate pull request adding one to three new JSON manifests and
any associated text guidance files in `bench/submissions/`. Keep each file
at or below 16 KiB. The offline check validates the submission format.
It cannot run the model, award a score or guarantee a listing.
