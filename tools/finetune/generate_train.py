"""Generate a small synthetic Ask suite and run the offline curation procedure."""

import argparse
import json
from pathlib import Path
import re
import subprocess

from filter_sft import encode, prepare, sha256
from train_sft import write_imatrix_calib
from training import load_splits

# Every case has its own fictional home, wording, list and item pool. No imported examples.
CASES = (
    ("Orchard trip", "Which item remains on Orchard trip?", "sun hat", "pear basket"),
    ("Puppet stage", "Check Puppet stage for the last missing supply.", "blue felt", "brass clips"),
    ("Bird walk", "Read the open item from Bird walk.", "field guide", "lens cloth"),
    ("Rainy crafts", "What do we still need for Rainy crafts?", "paper stars", "silver thread"),
)
SYSTEM = "Use the lists tool. Answer with the outstanding item only."
TOOLS = [{"type": "function", "function": {
    "name": "lists", "description": "Look up outstanding items on a shared list.",
    "parameters": {"type": "object", "properties": {"list": {"type": "string"}}, "required": ["list"]},
}}]


def generate_suite(directory, seed):
    households = directory / "households"
    households.mkdir(parents=True)
    manifest = {
        "schema_version": 1, "suite_id": f"train-lists-{seed}", "status": "draft",
        "title": "Synthetic shared lists", "today": "2026-06-15",
        "tiers": [{"id": "easy", "label": "Easy"}],
        "categories": [{"id": "lists", "label": "Shared lists"}],
    }
    (directory / "manifest.json").write_bytes(encode(manifest))
    fixtures, questions = [], []
    for index, (name, prompt, first, second) in enumerate(CASES):
        household = f"practice-{index}"
        household_seed = sha256(encode([seed, household]))
        item, done = (first, second) if int(household_seed[0], 16) % 2 else (second, first)
        fixture = {
            "id": household, "name": f"Practice home {index}", "time_zone": "UTC",
            "lists": [{"name": name, "items": [item], "ticked": [done]}],
        }
        fixtures.append(fixture)
        (households / f"{household}.json").write_bytes(encode(fixture))
        questions.append({
            "id": f"{household}-remaining", "household": household, "question": prompt,
            "tier": "easy", "category": "lists", "asking": "family_screen", "expected_answer": item,
            "rubric": {"kind": "facts", "must_contain_all": [[item]], "must_not_contain": [done]},
        })
    (directory / "questions.json").write_bytes(encode(questions))
    return manifest, fixtures, questions


def stub_trace(question, shopping, suite, *, student=False):
    """Two scripted trajectories share the same question and observation."""
    name = shopping["name"]
    observation = {"list": name, "items": shopping["items"]}
    answer = shopping["ticked" if student else "items"][0]
    grade = "pass" if question["expected_answer"] == answer else "fail"
    return {
        **suite, "schema_version": 1, "teacher_model": "checked-item-stub" if student else "open-item-stub",
        "question_id": question["id"], "household": question["household"], "question": question["question"],
        "policy": "confirm_all", "asking": question["asking"],
        "tier": question["tier"], "category": question["category"],
        "system": SYSTEM, "tools": TOOLS, "read_only_device": True, "small_guidance": False,
        "messages": [
            {"role": "user", "content": question["question"]},
            {"role": "assistant", "tool_calls": [{"id": "lookup", "type": "function",
              "function": {"name": "lists", "arguments": {"list": name}}}]},
            {"role": "tool", "tool_call_id": "lookup", "name": "lists",
             "content": encode(observation).decode().strip()},
            {"role": "assistant", "content": answer},
        ],
        "stats": {"model_calls": 2}, "verdict": grade, "det_verdict": grade,
        "ending": "answered", "final_answer": answer, "proposals": [],
    }


def validate_core(binary, directory, traces):
    """Run only local fixture loading and read probes on this generated suite."""
    def bench(command, *args):
        return json.loads(subprocess.check_output(
            [binary.resolve(), command, directory.resolve(), *args], timeout=60,
        ))

    result = bench("validate")
    if (result["ok"] is not True or result["warnings"] or result["questions"] != len(traces)
            or result["households"] != len(traces) or result["suite_id"] != traces[0]["suite_id"]):
        raise ValueError("unexpected core validation result")
    for trace in traces:
        call = trace["messages"][1]["tool_calls"][0]["function"]
        probe = bench("probe", "--household", trace["household"], "--tool", "lists",
                      "--args", json.dumps(call["arguments"]), "--asking", "family_screen")
        if probe["truncated"] or probe["result"] != json.loads(trace["messages"][2]["content"]):
            raise ValueError("scripted result differs from the core lookup")
    return {"suite_sha256": result["suite_sha256"], "harness_sha256": result["harness_sha256"],
            "binary_sha256": sha256(binary.read_bytes()), "probes": len(traces)}


def run(out, seed=42, revision=None, binary=None):
    out.mkdir(mode=0o700, parents=True)
    directory = out / "suite"
    manifest, fixtures, questions = generate_suite(directory, seed)
    suite = {
        "suite_id": manifest["suite_id"],
        "suite_sha256": sha256(encode([manifest, fixtures, questions])),
        "harness_sha256": sha256(encode([SYSTEM, TOOLS])),
    }

    def traces(student):
        return [stub_trace(q, fx["lists"][0], suite, student=student)
                for q, fx in zip(questions, fixtures, strict=True)]

    good, bad = traces(False), traces(True)
    core = validate_core(binary, directory, good) if binary else None
    # Exercise one losing teacher trial and one duplicated success.
    teacher = b"".join(encode(r) for r in [*good, good[0], dict(bad[0], teacher_model="open-item-stub")])
    student = b"".join(encode(r) for r in bad)
    (out / "teacher.jsonl").write_bytes(teacher)
    (out / "student.jsonl").write_bytes(student)
    data = out / "data"
    report = prepare(teacher, student, seed, data)
    digest = sha256(encode(report))
    for kind in ("sft", "dpo"):
        train, dev = load_splits(data / "manifest.json", digest, kind)
        if kind == "sft":
            write_imatrix_calib(train, out / "imatrix_calib.txt")
        if len(train) + len(dev) != len(questions):
            raise ValueError("incomplete example")

    scripts = ("generate_train", "filter_sft", "check_leakage", "build_dpo_pairs",
               "training", "train_sft", "train_dpo", "qat", "checkpoint")
    code = {name: sha256(Path(__file__).with_name(name + ".py").read_bytes()) for name in scripts}
    evidence = {
        "schema_version": 1, "kind": "synthetic-data-only", "product_revision": revision,
        "code_sha256": code, "seed": seed, "sampling": "scripted", "terms": "MIT OR Apache-2.0",
        "prompt_sha256": sha256(SYSTEM.encode()), "tools_sha256": sha256(encode(TOOLS)),
        "manifest_sha256": digest, "calibration_sha256": sha256((out / "imatrix_calib.txt").read_bytes()),
        "core_validation": core,
    }
    (out / "export.json").write_bytes(encode(evidence))
    return evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", required=True, type=Path, help="New output directory")
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--revision", help="Product commit ID for the export report")
    parser.add_argument("--hf-bench", type=Path, help="Also verify lookups with this trusted local binary")
    args = parser.parse_args()
    if args.revision is not None and not re.fullmatch(r"[a-f0-9]{40}|[a-f0-9]{64}", args.revision):
        parser.error("expected a full commit ID")
    try:
        result = run(args.out_dir, args.seed, args.revision, args.hf_bench)
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        parser.error(str(exc))
    print("Manifest SHA-256", result["manifest_sha256"])
    print("Export SHA-256", sha256(encode(result)))


if __name__ == "__main__":
    main()
