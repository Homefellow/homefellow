"""Shared offline data checks, token masking and opt-in local experiment setup."""

import argparse
import json
import math
import os
from pathlib import Path

from build_dpo_pairs import pair
from check_leakage import check_overlap
from checkpoint import fingerprint
from filter_sft import encode, reviewed_bytes, split_by_household
from qat import add_qat_args, qat_config_from_args


def load_splits(path, digest, kind):
    """Accept only the named files recorded by the reviewed curation manifest."""
    manifest = json.loads(reviewed_bytes(path, digest))
    if manifest["schema_version"] != 1 or not manifest["suite_id"].startswith("train-"):
        raise ValueError("expected a synthetic training manifest")
    splits = {}
    for split in ("train", "dev"):
        name = f"{kind}-{split}.jsonl"
        spec = manifest["files"].get(name)
        if not spec:
            raise ValueError(f"need {kind} examples in both splits")
        data = reviewed_bytes(path.parent / name, spec["sha256"])
        rows = [json.loads(line) for line in data.splitlines()]
        if len(rows) != spec["rows"] or not rows:
            raise ValueError("wrong row count")
        for row in rows:
            meta = row["meta"]
            if (manifest["households"].get(meta["household"]) != split
                    or any(meta[k] != manifest[k] for k in
                           ("suite_id", "suite_sha256", "harness_sha256", "teacher_model"))):
                raise ValueError("row does not match split or provenance")
            if kind == "dpo" and pair(row["chosen"], row["rejected"]) != row:
                raise ValueError("mismatched preference metadata")
        splits[split] = rows

    all_rows = splits["train"] + splits["dev"]
    households = manifest["households"]
    if split_by_household(households, manifest["split_seed"]) != households:
        raise ValueError("inconsistent household assignments")
    if kind == "sft" and set(households) != {row["meta"]["household"] for row in all_rows}:
        raise ValueError("missing household examples")
    questions = [{"id": r["meta"]["question_id"], "household": r["meta"]["household"],
                  "question": r.get("chosen", r)["messages"][1]["content"]} for r in all_rows]
    if check_overlap(questions) != manifest["public_questions_sha256"]:
        raise ValueError("public reference changed since curation")
    return splits["train"], splits["dev"]


def encode_with_assistant_mask(tokenizer, row, max_seq_len):
    """Require prefix-stable templates so labels cannot slide into user/tool tokens."""
    messages = row["messages"]

    def render(prefix, generate=False):
        ids = tokenizer.apply_chat_template(prefix, tools=row["tools"], tokenize=True,
                                            add_generation_prompt=generate, enable_thinking=False)
        return list(ids.input_ids if hasattr(ids, "input_ids") else ids)

    full = render(messages)
    if len(full) > max_seq_len:
        return None
    labels = [-100] * len(full)
    for i, msg in enumerate(messages):
        if msg["role"] == "assistant":
            before = render(messages[:i], True)
            after = render(messages[:i + 1])
            if (not before or len(before) >= len(after)
                    or before != after[:len(before)] or after != full[:len(after)]):
                raise ValueError("incompatible chat template for assistant-only loss")
            labels[len(before):len(after)] = full[len(before):len(after)]
    if all(label == -100 for label in labels):
        raise ValueError("no assistant tokens")
    return {"input_ids": full, "attention_mask": [1] * len(full), "labels": labels}


def parser_for(description, kind):
    parser = argparse.ArgumentParser(description=description, allow_abbrev=False)
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--manifest-sha256", required=True, help="Reviewed curation manifest digest")
    parser.add_argument("--out-dir", required=True, type=Path, help="New output directory")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true", help="Verify data without model libraries (default)")
    mode.add_argument("--train", action="store_true", help="Use a reviewed local model and GPU")
    parser.add_argument("--base-model", type=Path, help="Reviewed local Safetensors directory")
    parser.add_argument("--base-sha256", help="Reviewed checkpoint.py digest of the local model")
    parser.add_argument("--epochs", type=int, default=2)
    parser.add_argument("--lr", type=float, default=2e-4 if kind == "sft" else 1e-5)
    parser.add_argument("--grad-accum", type=int, default=8)
    parser.add_argument("--max-seq-len", type=int, default=6144)
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--merge", action="store_true", help="Also save merged Safetensors")
    add_qat_args(parser, default_start_ratio=0.5 if kind == "sft" else 0.0,
                 default_ramp_ratio=0.05 if kind == "sft" else 0.0)
    return parser


def setup(parser, kind):
    args = parser.parse_args()
    if min(args.epochs, args.grad_accum, args.max_seq_len) <= 0 or not 0 < args.lr < 1:
        parser.error("need positive epochs, accumulation, sequence length and learning rate below 1")
    if kind == "sft" and min(args.lora_r, args.lora_alpha) <= 0:
        parser.error("LoRA rank and alpha must be positive")
    if kind == "dpo" and not (0 < args.beta < math.inf and 0 <= args.rpo_alpha < math.inf):
        parser.error("need positive beta and nonnegative RPO weight")
    if args.train:
        if not args.base_model or not args.base_sha256 or not (args.base_model / "config.json").is_file():
            parser.error("--train requires --base-model with local config.json and --base-sha256")
        if kind == "dpo" and (not args.sft_adapter or not args.adapter_sha256
                              or not (args.sft_adapter / "adapter_model.safetensors").is_file()):
            parser.error("--train requires --sft-adapter with adapter_model.safetensors and --adapter-sha256")
        os.environ.update(HF_HUB_OFFLINE="1", HF_HUB_DISABLE_TELEMETRY="1",
                          HF_HUB_DISABLE_IMPLICIT_TOKEN="1", TRANSFORMERS_OFFLINE="1")
    elif (args.base_model or args.base_sha256 or args.merge
          or getattr(args, "sft_adapter", None) or getattr(args, "adapter_sha256", None)):
        parser.error("model options require explicit --train")
    try:
        config = qat_config_from_args(args)
        train, dev = load_splits(args.manifest, args.manifest_sha256, kind)
        if args.train:
            if fingerprint(args.base_model) != args.base_sha256:
                raise ValueError("base model differs from reviewed checkpoint")
            if kind == "dpo" and fingerprint(args.sft_adapter) != args.adapter_sha256:
                raise ValueError("adapter differs from reviewed checkpoint")
        args.out_dir.mkdir(mode=0o700, parents=True)
    except (OSError, ValueError, TypeError, IndexError, KeyError, AttributeError) as exc:
        parser.error(str(exc))
    settings = {k: v for k, v in vars(args).items() if k != "dry_run" and not isinstance(v, Path)}
    report = {"schema_version": 1, "method": kind, "settings": settings,
              "train_rows": len(train), "dev_rows": len(dev)}
    (args.out_dir / "recipe.json").write_bytes(encode(report))
    print(f"{kind}: {len(train)} train, {len(dev)} dev")
    return args, config, train, dev


def local_model(args):
    import torch
    from transformers import AutoModelForCausalLM, AutoTokenizer, set_seed

    if not torch.cuda.is_available() or not torch.cuda.is_bf16_supported():
        raise SystemExit("these optional recipes require a CUDA device supporting BF16")
    set_seed(args.seed)
    path = str(args.base_model.resolve())
    tokenizer = AutoTokenizer.from_pretrained(path, local_files_only=True, trust_remote_code=False)
    if tokenizer.pad_token is None:
        tokenizer.pad_token = tokenizer.eos_token
    model = AutoModelForCausalLM.from_pretrained(
        path, local_files_only=True, trust_remote_code=False, use_safetensors=True,
        torch_dtype=torch.bfloat16, device_map={"": 0},
    )
    model.config.use_cache = False
    return tokenizer, model


def save_model(args, model, tokenizer, report):
    from importlib.metadata import version

    report["schema_version"] = 1
    report["libraries"] = {p: version(p) for p in ("torch", "transformers", "peft", "accelerate", "safetensors")}
    report["artifacts"] = {}
    for name in (["adapter", "merged-bf16"] if args.merge else ["adapter"]):
        if name == "merged-bf16":
            model = model.merge_and_unload()
        model.save_pretrained(str(args.out_dir / name), safe_serialization=True)
        tokenizer.save_pretrained(str(args.out_dir / name))
        report["artifacts"][name] = fingerprint(args.out_dir / name)
    (args.out_dir / "train_manifest.json").write_bytes(encode(report))
