"""Curate reviewed, synthetic hf-bench trace files into supervised and preference rows."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re

from build_dpo_pairs import pair
from check_leakage import check_overlap, norm_text

BAD_LEAK_RE = re.compile(r"</?(?:tool_call|function|parameter|think)\b", re.I)
META = ("suite_id", "suite_sha256", "harness_sha256", "household", "question_id",
        "teacher_model", "category", "tier", "policy", "read_only_device", "small_guidance")


def encode(obj):
    return (json.dumps(obj, sort_keys=True, ensure_ascii=False, allow_nan=False,
                       separators=(",", ":")) + "\n").encode()


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def write_rows(path, rows):
    data = b"".join(encode(row) for row in rows)
    with path.open("xb") as f:
        f.write(data)
    return sha256(data)


def reviewed_bytes(path, digest):
    if not re.fullmatch(r"[a-f0-9]{64}", digest):
        raise ValueError("expected a reviewed SHA-256 digest")
    data = path.read_bytes()
    if sha256(data) != digest:
        raise ValueError("input does not match reviewed SHA-256")
    return data


def nonempty(value):
    return isinstance(value, str) and bool(value.strip())


def call_count(trace):
    calls = trace["stats"]["model_calls"]
    return len(calls) if isinstance(calls, list) else calls


def format_sft_record(trace, *, student=False):
    """Accept one complete user turn, with zero or more matching call/result rounds."""
    expected = "fail" if student else "pass"
    if (trace["verdict"] != expected or trace["det_verdict"] != expected
            or trace["ending"] != "answered" or trace.get("spurious_writes", 0)):
        raise ValueError("grade")
    meta = {k: trace[k] for k in META}
    if (trace["schema_version"] != 1 or not trace["suite_id"].startswith("train-")
            or any(not nonempty(meta[k]) for k in META[:-2])
            or any(type(meta[k]) is not bool for k in META[-2:])
            or not all(re.fullmatch("[a-f0-9]{64}", meta[k]) for k in ("suite_sha256", "harness_sha256"))
            or meta["policy"] not in ("confirm_all", "auto_add")
            or trace.get("follow_up_of") or not nonempty(trace["system"])
            or not nonempty(trace["question"])
            or not re.fullmatch(r"[a-zA-Z0-9_.-]+", meta["household"])
            or not re.fullmatch(r"[a-zA-Z0-9_.-]+", meta["question_id"])):
        raise ValueError("metadata")
    count = call_count(trace)
    if type(count) is not int or not 1 <= count <= 6:
        raise ValueError("call count")

    tools = trace["tools"]
    schemas = {t["function"]["name"]: t["function"]["parameters"]
               for t in tools if t["type"] == "function"}
    if not schemas or len(schemas) != len(tools):
        raise ValueError("tool definitions")
    if trace.get("asking") == "family_screen" and not meta["read_only_device"]:
        raise ValueError("expected a read-only Family Screen")
    if meta["read_only_device"] and (trace["proposals"] or any(k.endswith("_write") for k in schemas)):
        raise ValueError("unexpected write capabilities")
    messages = trace["messages"]
    if (len(messages) < 2 or messages[0] != {"role": "user", "content": trace["question"]}
            or messages[-1]["role"] != "assistant" or not nonempty(messages[-1].get("content"))
            or messages[-1]["content"] != trace["final_answer"]):
        raise ValueError("incomplete turn")

    result = [{"role": "system", "content": trace["system"]}, messages[0]]
    pending, seen = {}, set()
    for i, msg in enumerate(messages[1:], 1):
        content = msg.get("content") or ""
        if pending:
            if (msg["role"] != "tool" or not nonempty(content)
                    or pending.pop(msg["tool_call_id"]) != msg["name"]):
                raise ValueError("mismatched tool result")
            result.append({k: msg[k] for k in ("role", "name", "tool_call_id", "content")})
            continue
        if msg["role"] != "assistant" or BAD_LEAK_RE.search(content):
            raise ValueError("malformed assistant turn")
        entry = {"role": "assistant", "content": content}
        calls = msg.get("tool_calls", [])
        if bool(calls) != (i < len(messages) - 1) or len(calls) > 3:
            raise ValueError("unexpected tool call")
        for call in calls:
            cid, fn = call["id"], call["function"]
            schema = schemas[fn["name"]]
            args = fn["arguments"]
            if (not nonempty(cid) or cid in seen or call["type"] != "function"
                    or not isinstance(args, dict) or not set(schema["required"]).issubset(args)
                    or not args.keys() <= schema["properties"].keys()
                    or not all(isinstance(v, str) for v in args.values())):
                raise ValueError("invalid tool call")
            seen.add(cid)
            pending[cid] = fn["name"]
            entry.setdefault("tool_calls", []).append({
                "id": cid, "type": "function",
                "function": {"name": fn["name"], "arguments": fn["arguments"]},
            })
        result.append(entry)
    if sum(m["role"] == "assistant" for m in result) > count:
        raise ValueError("missing model call")
    return {"messages": result, "tools": tools,
            "meta": {**meta, "view": "nothink", "asking": trace.get("asking")}}


def curate(data, student=False):
    rows, costs, dropped = {}, {}, Counter()
    for line in data.splitlines():
        try:
            trace = json.loads(line)
            row = format_sft_record(trace, student=student)
            encode(row)  # also reject invalid Unicode and non-finite JSON numbers
        except (ValueError, TypeError, KeyError, IndexError, AttributeError):
            dropped["invalid_or_failed_grade"] += 1
            continue
        key = trace["question_id"]
        if key in rows:
            prev = rows[key]
            if (prev["meta"] != row["meta"] or prev["messages"][:2] != row["messages"][:2]
                    or prev["tools"] != row["tools"]):
                raise ValueError("inconsistent trials for the same question")
            dropped["duplicate"] += 1
            if costs[key] <= call_count(trace):
                continue
        rows[key], costs[key] = row, call_count(trace)
    if not rows:
        raise ValueError("no usable traces")
    if len({r["meta"]["teacher_model"] for r in rows.values()}) != 1:
        raise ValueError("mixed source models")
    return rows, dropped


def split_by_household(ids, seed):
    households = set(ids)
    if len(households) < 2 or len(households) != len({norm_text(h) for h in households}):
        raise ValueError("need at least two distinct, consistently named households")
    ordered = sorted(households, key=lambda h: sha256(encode([seed, h])))
    dev = set(ordered[:max(1, len(ordered) // 5)])
    return {h: ("dev" if h in dev else "train") for h in ordered}


def prepare(teacher, student, seed, out):
    rows, drops = curate(teacher)
    identities = {(r["meta"]["suite_id"], r["meta"]["suite_sha256"],
                   r["meta"]["harness_sha256"], r["meta"]["teacher_model"]) for r in rows.values()}
    if len(identities) != 1:
        raise ValueError("mixed suites, harnesses or teachers")
    public_sha = check_overlap([{"id": key, "household": r["meta"]["household"],
                                 "question": r["messages"][1]["content"]} for key, r in rows.items()])
    assignments = split_by_household((r["meta"]["household"] for r in rows.values()), seed)
    pairs, student_drops = {}, Counter()
    if student is not None:
        failures, student_drops = curate(student, student=True)
        for key, rejected in failures.items():
            if key in rows:
                pairs[key] = pair(rows[key], rejected)
            else:
                student_drops["no_clean_teacher"] += 1
        if {assignments[p["meta"]["household"]] for p in pairs.values()} != {"train", "dev"}:
            raise ValueError("need matching pairs in both splits")

    out.mkdir(mode=0o700, parents=True)
    files = {}
    for kind, records in (("sft", rows), ("dpo", pairs)):
        for split in ("train", "dev"):
            subset = [r for r in records.values() if assignments[r["meta"]["household"]] == split]
            if subset:
                name = f"{kind}-{split}.jsonl"
                files[name] = {"rows": len(subset), "sha256": write_rows(out / name, subset)}
    suite, suite_sha, harness, model = identities.pop()
    report = {"schema_version": 1, "suite_id": suite, "suite_sha256": suite_sha,
              "harness_sha256": harness, "teacher_model": model, "teacher_sha256": sha256(teacher),
              "student_sha256": sha256(student) if student is not None else None,
              "public_questions_sha256": public_sha, "split_seed": seed, "households": assignments,
              "teacher_drops": drops, "student_drops": student_drops, "files": files}
    (out / "manifest.json").write_bytes(encode(report))
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--teacher", type=Path, required=True)
    parser.add_argument("--teacher-sha256", required=True)
    parser.add_argument("--student", type=Path)
    parser.add_argument("--student-sha256")
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--out-dir", type=Path, required=True)
    args = parser.parse_args()
    if bool(args.student) != bool(args.student_sha256):
        parser.error("provide both student file and reviewed digest")
    try:
        teacher = reviewed_bytes(args.teacher, args.teacher_sha256)
        student = reviewed_bytes(args.student, args.student_sha256) if args.student else None
        report = prepare(teacher, student, args.seed, args.out_dir)
        print("Manifest SHA-256", sha256(encode(report)))
    except (OSError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
