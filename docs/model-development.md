# Developing an Ask model

The [optional tools](../tools/finetune/README.md) exercise a training
procedure with four invented households. A scripted teacher reads the
remaining item on a shared list. A second script gives the checked-off item
as a deliberately wrong answer. The exercise runs locally without accounts,
network requests, model weights, a GPU or third-party Python packages.

## Run the example twice

Use Python 3.11 or later, Git and a shell at the repository root. Keep the
temporary folder outside the checkout. The commands require fresh output
directories so an earlier result survives a failed retry.

```sh
work=$(mktemp -d)
rev=$(git rev-parse HEAD)
for name in first second; do
  python3 -BS tools/finetune/generate_train.py \
    --seed 42 --revision "$rev" --out-dir "$work/$name"
done
diff -r "$work/first" "$work/second"

manifest="$work/first/data/manifest.json"
pin=$(python3 -ISB -c 'import json,sys; print(json.load(open(sys.argv[1]))["manifest_sha256"])' "$work/first/export.json")
for recipe in sft dpo; do
  python3 -BS "tools/finetune/train_$recipe.py" --dry-run --qat \
    --manifest "$manifest" --manifest-sha256 "$pin" --out-dir "$work/$recipe"
done
python3 -IBS -m unittest discover -s tools/finetune
```

Expect an empty diff. Each dry run reports **3 train, 1 dev**. One failed
trial and one duplicate are excluded from the teacher's six trials.
The four chosen examples and four preference pairs use the same household
assignments. The calibration text contains only training conversations.
The dry runs check the data and recipe options. They perform no optimization
and yield no model score. The standard-library run skips three optional
PyTorch tensor tests.

| Output in `first/` | What it records |
| --- | --- |
| `suite/` | A draft suite in [hf-bench format](../crates/core/src/bin/hf-bench/bench.rs). Each home has a distinct list, wording and item pool. |
| `teacher.jsonl`, `student.jsonl` | Scripted single-question traces with calls, observations and graded outcomes. |
| `data/manifest.json` | Input digests, source identity, split seed, assignments, rejected counts and SHA-256 of each generated dataset. |
| `data/{sft,dpo}-{train,dev}.jsonl` | Supervised conversations and matched pairs of chosen and rejected conversations. |
| `export.json` | Separate evidence for these synthetic data, including code hashes, supplied revision, sampling method, terms, prompt, tools, calibration and manifest digests. |

The example reads the digest it just generated for convenience. For another
person's artifacts, compare the digest against an independently reviewed
record. Keep the full revision, export digest and exact input bytes together.

### Check the observations with the real core

If the locked Rust dependencies are cached, build the local harness offline.
Use a trusted binary built from the revision being tested.

```sh
cargo build --locked --offline -p homefellow-core --bin hf-bench
python3 -BS tools/finetune/generate_train.py --revision "$rev" \
  --hf-bench "${CARGO_TARGET_DIR:-target}/debug/hf-bench" --out-dir "$work/core"
diff -r "$work/first/data" "$work/core/data"
```

Only `validate` and `probe` run. The harness loads the new fixtures into
disposable SQLite stores and looks up each list as a Family Screen.
Any warning or differing result stops the example. Check `core_validation`
in `export.json` for four probes and the binary, suite and harness digests.
The scripted teacher's own suite and tool hashes in the data manifest use
the example's serialization. Keep those separate from the Rust hashes.

## Curate a new experiment

1. Specify the capability, update the [Ask schema](../crates/core/src/ask/tools.rs)
   and exercise the real approval and privacy rules on disposable stores.
   Compare a baseline on the [public benchmark](../bench/README.md). Keep
   the benchmark exclusively for evaluation.
2. Make a separate fictional suite with an ID beginning with `train-`.
   Reserve independent households, seeds and paraphrases for development.
   Give each question a unique ID. Keep a household and its variations
   together. Validate the suite before collecting any traces.
3. Use only a teacher whose terms allow the intended use of its outputs.
   Record the source, terms, code revision, teacher and tokenizer digests,
   prompt and tool definitions, sampling parameters, seeds and any revisions
   to the cases. A separately run, reviewed local `hf-bench run` can supply
   schema version 1 JSONL via `--export-traces`. Inspect samples, failures and
   proposals against the real core. Keep raw records in controlled storage.
4. Run the curator with explicit files and their reviewed SHA-256 digests.
   For a supervised-only run omit both student options.

```sh
python3 -BS tools/finetune/filter_sft.py \
  --teacher "$teacher" --teacher-sha256 "$teacher_sha" \
  --student "$student" --student-sha256 "$student_sha" \
  --seed 42 --out-dir "$work/curated"
```

The curator accepts one completed user turn per trace with up to six
model calls. It checks both grades, call arguments, paired tool results and
the final answer, excludes separate reasoning fields and keeps the cheaper
duplicate by call count. Rejected records stay in the original file.
A preference pair needs the same prompt, tools, household, policy and harness,
a passing teacher and a failing student. Both splits need pairs to run DPO.
The scripts rank households by a seeded digest and reserve one fifth
(rounded down, minimum one) for development. Freeze the input cohort
and its assignments across experiments.

The [overlap check](../tools/finetune/check_leakage.py) reads only the
[public reference questions](../bench/suites/v1.0/questions.json). It
checks IDs, normalized prompts and shared seven-word sequences across
households. Review semantic overlap separately. Keep blind questions and
answers inaccessible to training, teachers, ordinary CI and shared caches.
An independent evaluator can reject overlap using training-side IDs alone.
Never use hidden failures to generate training cases.

## Optional local fitting

Start with supervised fine-tuning (SFT) using a low-rank adapter. Measure
direct preference optimization (DPO) and quantization-aware training (QAT)
separately. A tooling change may need no training at all.

Use an isolated environment with a BF16-capable CUDA device, PyTorch,
Transformers, PEFT, Accelerate, Safetensors and the tokenizer dependencies
for the selected causal language model. Pin the compatible versions and
record the hardware. These experimental recipes require a built-in model
architecture, a tool-aware chat template with stable token prefixes and
flat, self-contained local directories of regular files. Review the
licenses, tokenizer template, configurations and weights. Use
`python3 -BS tools/finetune/checkpoint.py "$base"` to fingerprint the
dedicated model folder. The digest covers every file name and SHA-256.
Keep the folder immutable after review.

Both trainer commands accept the manifest and pin shown above. For a
reviewed experiment, replace `--dry-run` with `--train --base-model "$base"
--base-sha256 "$base_pin"` and use a new output directory. DPO additionally
needs `--sft-adapter "$adapter" --adapter-sha256 "$adapter_pin"` from the
matching SFT run. Leave `--qat` off for a baseline. `--merge` additionally
writes merged Safetensors. Training uses local files with remote model code
disabled. It skips oversized examples and stops on an incompatible template.
Check `recipe.json`, `train_manifest.json` and the resulting artifact digests.
A QAT run simulates rounding. Measure the final quantized file in its target
runtime. Run the optional tensor tests with `python3 -IB -m unittest discover
-s tools/finetune` in the prepared environment.

## Verify the files independently

The [V1 packager](../tools/finetune/prepare_v1_models.py) accepts the exact
fused GGUF exports for the [native catalog](../assets/lists/models.json).
Given those reviewed files, run `python3 -BS tools/finetune/prepare_v1_models.py
"$exports" "$work/packages" --check-browser`. It splits projection descriptors,
preserves tensor bytes and links each verified file into the new directory.
The browser check compares the original fused files with the separate
[compact](../apps/web/ui/ask/compact.json) and
[release](../apps/web/ui/ask/release.json) pins. Omit the flag to check
native packages alone. Only a complete run writes the package receipt
`export.json`. A failure can leave earlier verified files in that directory.
The tests generate miniature GGUF files. No historical exports are supplied.
For Homefellow Ask 2B V1, run the
[public smoke test](../bench/README.md#choosing-the-homefellow-ask-2b-v1-file)
on the split package before scheduling a full evaluation.

For a new candidate, record its converter revision, quantization settings,
calibration digest, sizes, hashes and [distribution terms](distribution.md).
Compare the same suite, scorer, harness and prompt revisions. Recheck
invented facts, unrequested writes, refusals and approvals. Freeze the
candidate before independent blind evaluation. Keep only approved aggregate
results for that suite. Verify download, offline loading, memory and response
time on the claimed devices. Publishing requires separate review.
