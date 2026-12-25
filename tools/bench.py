#!/usr/bin/env python3
"""Homefellow Family AI Benchmark CLI & Local Review Studio.

Zero external Python dependencies (stdlib only). Calls Homefellow's real Rust
`hf-bench` binary so every household validation, tool probe, and model run
executes against the real SQLite `Store` and Ask tool layer.

Supports BOTH:
  - Public suites under `bench/suites/<suite-id>/`
  - Private held-out suites under `bench-private/suites/<suite-id>/` (gitignored,
    hard-blocked from publishing to `bench/output/bench/data/bundle.json`)

Commands:
  validate [suite_dir]   Validate households in real SQLite Store & print suite SHA-256
  probe    <suite_dir>   Run one real Homefellow tool against a household fixture
  run      <suite_dir>   Run the suite against a local model (URL or GGUF) + optional guidance override
  regrade  <suite_dir>   Re-grade an existing result JSON with a semantic LLM judge without re-running
  failures <run.json>    Compact human/agent failure report with tool traces & emitted proposals
  diff     <runA> <runB> Compare two benchmark run JSONs (fixes, regressions, speed/token deltas)
  verify                 Submission verification runner (SHA-256 check + public & held-out suites)
  validate-submission    Validate a PR leaderboard submission manifest JSON (schema, host, budget)
  validate-results       Validate local bench/results/*.json integrity (schema, SHA, judge errors)
  verify-submission      Run public checks and optional held-out checks for a submission manifest
  review   [suite_dir]   Export a human-readable Markdown review sheet
  publish  [suite_dir]   Build bench/output/bench/data/bundle.json (public suites only)
  studio   [suite_dir]   Launch dedicated left-sidebar Review Studio web app
"""

from __future__ import annotations

import argparse
import concurrent.futures
import hashlib
import http.server
import json
import mimetypes
import os
import re
import shutil
import socketserver
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import urllib.request
import uuid
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
PUBLIC_SUITES_DIR = REPO_ROOT / "bench" / "suites"
PRIVATE_SUITES_DIR = REPO_ROOT / "bench-private" / "suites"
DEFAULT_SUITE = PUBLIC_SUITES_DIR / "v1.0"
OFFICIAL_JUDGE_MODEL = "openai/gpt-4.1-mini"
RESULTS_DIR = REPO_ROOT / "bench" / "results"
PRIVATE_RESULTS_DIR = REPO_ROOT / "bench-private" / "results"
WEB_PUBLIC = REPO_ROOT / "bench" / "output"
BUNDLE_OUT = WEB_PUBLIC / "bench" / "data" / "bundle.json"
STUDIO_DIR = REPO_ROOT / "tools" / "bench_studio"
GUIDANCE_FULL_PATH = REPO_ROOT / "crates" / "core" / "src" / "ask" / "guidance.txt"
GUIDANCE_SMALL_PATH = REPO_ROOT / "crates" / "core" / "src" / "ask" / "guidance_small.txt"
MODELS_CATALOG_PATH = REPO_ROOT / "assets" / "lists" / "models.json"
DEFAULT_MODEL_BASE_URL = os.environ.get("HF_MODEL_BASE_URL", "https://releases.homefellow.org/models").rstrip("/")
CACHE_DIR = Path.home() / ".cache" / "homefellow-bench"

SAFE_ID_RE = re.compile(r"^[a-z0-9][a-z0-9._-]{0,47}$")


def cargo_env() -> dict[str, str]:
    env = os.environ.copy()
    cargo_bin = str(Path.home() / ".cargo" / "bin")
    if cargo_bin not in env.get("PATH", "").split(os.pathsep):
        env["PATH"] = f"{cargo_bin}{os.pathsep}{env.get('PATH', '')}"
    return env


def hf_bench_binary(feature: str = "") -> Path:
    """Ask Cargo which executable it built for this workspace and feature set."""
    # A shared target directory can contain a newer binary for a different
    # worktree, target or TLS configuration. Cargo checks its full inputs.
    cmd = ["cargo", "build", "--locked", "-p", "homefellow-core", "--bin", "hf-bench",
           "--message-format=json-render-diagnostics"]
    if feature:
        cmd.extend(["--release", "--features", feature])
    result = subprocess.run(cmd, cwd=REPO_ROOT, env=cargo_env(), check=True,
                            stdout=subprocess.PIPE, text=True)
    binaries = []
    for line in result.stdout.splitlines():
        event = json.loads(line)
        if (event["reason"] == "compiler-artifact" and event["target"]["name"] == "hf-bench"
                and event.get("executable")):
            binaries.append(Path(event["executable"]))
    if len(binaries) != 1 or not binaries[0].is_file():
        raise RuntimeError("Expected one hf-bench executable from Cargo")
    return binaries[0]


def run_hf_bench(args: list[str]) -> Any:
    bin_path = hf_bench_binary()
    proc = subprocess.run(
        [str(bin_path), *args],
        cwd=str(REPO_ROOT),
        env=cargo_env(),
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        msg = (proc.stderr or proc.stdout or f"exit {proc.returncode}").strip()
        raise RuntimeError(msg)
    return json.loads(proc.stdout)


def require_native_artifact(digest: str) -> None:
    """Catch the known V1 browser export before downloading it for native scoring."""
    browser = json.loads((REPO_ROOT / "apps/web/ui/ask/release.json").read_text(encoding="utf-8"))
    if browser["artifact"] == "homefellow-ask-2b-v1-q4_k_m.gguf" and digest.strip().lower() == browser["sha256"]:
        raise ValueError("This V1 browser export requires the split GGUF for native scoring. "
                         "See bench/submissions/homefellow-ask-2b-v1-native.json")


def runtime_failed(run: dict[str, Any]) -> bool:
    # Older graders returned exit 0 and even passed latency checks with no working runtime.
    errors = {"error:ask_model_broken", "error:ask_no_model", "error:ask_unavailable"}
    records = run.get("results")
    return (not isinstance(records, list) or not records or
            any(not isinstance(row, dict) or row.get("ended") in errors for row in records))


def checked_run(raw: str) -> dict[str, Any]:
    run = json.loads(raw)
    if runtime_failed(run):
        raise RuntimeError("Missing results or model runtime failure. No score or timing verdict.")
    return run


def invoke_model_run(
    suite_dir: Path,
    *,
    model: str,
    url: str = "",
    gguf: str = "",
    quant: str = "Q4_K_M",
    size_mb: float | None = None,
    tier: str = "phone",
    hardware: str = "Local machine",
    thinking: str = "",
    thinking_budget: int | None = None,
    visible_limit: int | None = None,
    sim_tier: str = "",
    context_bytes: int | None = None,
    api_key_env: str = "",
    judge_url: str = "",
    judge_model: str = "",
    judge_api_key_env: str = "",
    only_approved: bool = False,
    household: str = "",
    question_id: str = "",
    q_tier: str = "",
    category: str = "",
    retest_failures: str = "",
    trials: int = 1,
    jsonl_path: str = "",
    guidance_file: str = "",
    guidance_small_file: str = "",
    small_guidance: str = "",
    out_path: Path | None = None,
    bin_path: Path | None = None,
) -> dict[str, Any]:
    if bin_path is not None:
        cmd = [str(bin_path), "run"]
    else:
        if gguf:
            features = "local-model,agent-rustls" if (url.startswith("https://") or judge_url.startswith("https://")) else "local-model"
        elif url.startswith("https://") or judge_url.startswith("https://"):
            features = "agent-rustls"
        else:
            features = "agent"
        cmd = [
            "cargo",
            "run",
            "--locked",
            "--release",
            "-p",
            "homefellow-core",
            "--features",
            features,
            "--bin",
            "hf-bench",
            "--",
            "run",
        ]
    cmd.extend([
        str(suite_dir),
        "--model",
        model,
        "--quant",
        quant,
        "--tier",
        tier,
        "--hardware",
        hardware,
    ])
    if url:
        cmd.extend(["--url", url])
    if gguf:
        cmd.extend(["--gguf", gguf])
    if size_mb is not None:
        cmd.extend(["--size-mb", str(size_mb)])
    if thinking:
        cmd.extend(["--thinking", thinking])
    if thinking_budget is not None:
        cmd.extend(["--thinking-budget", str(thinking_budget)])
    if visible_limit is not None:
        cmd.extend(["--visible-limit", str(visible_limit)])
    if sim_tier:
        cmd.extend(["--sim-tier", sim_tier])
    if context_bytes is not None:
        cmd.extend(["--context-bytes", str(context_bytes)])
    if api_key_env:
        cmd.extend(["--api-key-env", api_key_env])
    if judge_url:
        cmd.extend(["--judge-url", judge_url])
    if judge_model:
        cmd.extend(["--judge-model", judge_model])
    if judge_api_key_env:
        cmd.extend(["--judge-api-key-env", judge_api_key_env])
    if only_approved:
        cmd.append("--only-approved")
    if household:
        cmd.extend(["--household", household])
    if question_id:
        cmd.extend(["--id", question_id])
    if q_tier:
        cmd.extend(["--q-tier", q_tier])
    if category:
        cmd.extend(["--category", category])
    if retest_failures:
        cmd.extend(["--retest-failures", retest_failures])
    if trials > 1:
        cmd.extend(["--trials", str(trials)])
    if jsonl_path:
        cmd.extend(["--jsonl", jsonl_path])
    if guidance_file:
        cmd.extend(["--guidance-file", guidance_file])
    if guidance_small_file:
        cmd.extend(["--guidance-small-file", guidance_small_file])
    if small_guidance:
        cmd.extend(["--small-guidance", small_guidance])
    if out_path is not None:
        out_path.parent.mkdir(parents=True, exist_ok=True)
        cmd.extend(["--out", str(out_path)])
        # Stream stderr live so Cargo builds and per-question progress are visible in long runs.
        proc = subprocess.run(cmd, cwd=str(REPO_ROOT), env=cargo_env(), stdout=subprocess.PIPE, stderr=None, text=True)
        if proc.returncode != 0:
            msg = (proc.stdout or f"hf-bench failed with exit {proc.returncode}").strip()
            raise RuntimeError(msg)
        return checked_run(out_path.read_text(encoding="utf-8"))

    proc = subprocess.run(cmd, cwd=str(REPO_ROOT), env=cargo_env(), capture_output=True, text=True)
    if proc.returncode != 0:
        msg = (proc.stderr or proc.stdout or f"exit {proc.returncode}").strip()
        raise RuntimeError(msg)
    return checked_run(proc.stdout)


def is_private_suite(suite_dir: Path) -> bool:
    try:
        suite_dir.resolve().relative_to(PRIVATE_SUITES_DIR.resolve().parent)
        return True
    except ValueError:
        return False


def list_all_suites() -> list[dict[str, Any]]:
    suites: list[dict[str, Any]] = []
    for visibility, root in (("public", PUBLIC_SUITES_DIR), ("private", PRIVATE_SUITES_DIR)):
        if not root.exists():
            continue
        for p in sorted(root.iterdir()):
            manifest_path = p / "manifest.json"
            if not p.is_dir() or not manifest_path.is_file():
                continue
            try:
                m = json.loads(manifest_path.read_text(encoding="utf-8"))
                q_count = len(json.loads((p / "questions.json").read_text(encoding="utf-8")))
                h_count = len(list((p / "households").glob("*.json"))) if (p / "households").exists() else 0
                suites.append(
                    {
                        "key": f"{visibility}:{p.name}",
                        "visibility": visibility,
                        "dir_name": p.name,
                        "suite_id": m.get("suite_id", p.name),
                        "title": m.get("title", p.name),
                        "status": m.get("status", "draft"),
                        "questions": q_count,
                        "households": h_count,
                        "path": str(p),
                    }
                )
            except Exception as exc:
                print(f"warning: skipping suite {p}: {exc}", file=sys.stderr)
    return suites


def resolve_suite_key(key: str | None, fallback: Path) -> Path:
    if not key:
        return fallback
    if ":" in key:
        vis, name = key.split(":", 1)
        if vis in ("public", "private") and SAFE_ID_RE.match(name):
            base = PUBLIC_SUITES_DIR if vis == "public" else PRIVATE_SUITES_DIR
            cand = (base / name).resolve()
            if cand.is_dir() and (cand / "manifest.json").is_file():
                return cand
    raise ValueError(f"unknown suite '{key}'")


def read_suite_disk(suite_dir: Path) -> dict[str, Any]:
    manifest = json.loads((suite_dir / "manifest.json").read_text(encoding="utf-8"))
    households: dict[str, Any] = {}
    hh_dir = suite_dir / "households"
    for p in sorted(hh_dir.glob("*.json")):
        fx = json.loads(p.read_text(encoding="utf-8"))
        households[fx["id"]] = fx
    questions = json.loads((suite_dir / "questions.json").read_text(encoding="utf-8"))
    report = run_hf_bench(["validate", str(suite_dir)])
    return {
        "manifest": manifest,
        "households": households,
        "questions": questions,
        "suite_sha256": report["suite_sha256"],
        "validation": report,
    }


def read_results(suite_id: str | None = None, include_private: bool = False) -> list[dict[str, Any]]:
    dirs = [RESULTS_DIR]
    if include_private:
        dirs.append(PRIVATE_RESULTS_DIR)
    out: list[dict[str, Any]] = []
    for d in dirs:
        if not d.exists():
            continue
        for p in sorted(d.glob("*.json")):
            try:
                data = json.loads(p.read_text(encoding="utf-8"))
                if suite_id and data.get("suite_id") != suite_id:
                    continue
                data["_file"] = p.name
                out.append(data)
            except Exception as exc:
                print(f"warning: skipping {p.name}: {exc}", file=sys.stderr)
    return out


def compute_diff(run_a: dict[str, Any], run_b: dict[str, Any]) -> dict[str, Any]:
    map_a = {r["id"]: r for r in (run_a.get("results") or [])}
    map_b = {r["id"]: r for r in (run_b.get("results") or [])}
    all_ids = sorted(set(map_a) | set(map_b))

    fixes: list[dict[str, Any]] = []
    regressions: list[dict[str, Any]] = []
    still_failing: list[dict[str, Any]] = []
    both_pass = 0

    for qid in all_ids:
        a = map_a.get(qid)
        b = map_b.get(qid)
        va = a.get("verdict") if a else "missing"
        vb = b.get("verdict") if b else "missing"
        item = {
            "id": qid,
            "tier": (b or a or {}).get("tier", ""),
            "category": (b or a or {}).get("category", ""),
            "question": (b or a or {}).get("question", ""),
            "verdict_a": va,
            "verdict_b": vb,
            "answer_a": (a or {}).get("answer", ""),
            "answer_b": (b or {}).get("answer", ""),
            "reason_a": (a or {}).get("reason", ""),
            "reason_b": (b or {}).get("reason", ""),
            "seconds_a": (a or {}).get("seconds"),
            "seconds_b": (b or {}).get("seconds"),
        }
        if va != "pass" and vb == "pass":
            fixes.append(item)
        elif va == "pass" and vb != "pass":
            regressions.append(item)
        elif va == "pass" and vb == "pass":
            both_pass += 1
        else:
            still_failing.append(item)

    sa = run_a.get("summary") or {}
    sb = run_b.get("summary") or {}
    delta = lambda k: round(float(sb.get(k, 0) or 0) - float(sa.get(k, 0) or 0), 2)

    return {
        "model_a": (run_a.get("model") or {}).get("name", "Run A"),
        "model_b": (run_b.get("model") or {}).get("name", "Run B"),
        "harness_a": (run_a.get("harness") or {}).get("sha256", "")[:8],
        "harness_b": (run_b.get("harness") or {}).get("sha256", "")[:8],
        "deltas": {
            "overall_pct": delta("overall_pct"),
            "median_seconds": delta("median_seconds"),
            "p95_seconds": delta("p95_seconds"),
            "avg_tool_calls": delta("avg_tool_calls"),
            "avg_thinking_tokens": delta("avg_thinking_tokens"),
        },
        "summary_a": sa,
        "summary_b": sb,
        "counts": {
            "fixes": len(fixes),
            "regressions": len(regressions),
            "both_pass": both_pass,
            "still_failing": len(still_failing),
        },
        "fixes": fixes,
        "regressions": regressions,
        "still_failing": still_failing,
    }


def catalog_models_state(downloads: dict[str, dict[str, Any]] | None = None) -> list[dict[str, Any]]:
    if not MODELS_CATALOG_PATH.is_file():
        return []
    raw = json.loads(MODELS_CATALOG_PATH.read_text(encoding="utf-8"))
    out: list[dict[str, Any]] = []
    for m in raw.get("models") or []:
        mid = m["id"]
        sha = str(m.get("sha256", "")).lower()
        fname = m["file"]
        url = m.get("url") or f"{DEFAULT_MODEL_BASE_URL}/{fname}"
        local_path = CACHE_DIR / f"{sha[:12]}-{fname}"
        cached = local_path.is_file() and local_path.stat().st_size == int(m.get("bytes", 0))
        size_mb = int(m.get("bytes", 0)) / (1024 * 1024)
        tier = tier_for_size_mb(size_mb)
        dl = (downloads or {}).get(mid)
        out.append(
            {
                "id": mid,
                "name": m["name"],
                "file": fname,
                "bytes": int(m.get("bytes", 0)),
                "size_mb": round(int(m.get("bytes", 0)) / (1024 * 1024), 1),
                "size_words": m.get("size_words", ""),
                "line": m.get("line", ""),
                "sha256": sha,
                "url": url,
                "tier": tier,
                "can_think": bool(m.get("can_think")),
                "recommended": bool(m.get("recommended")),
                "cached": cached,
                "local_path": str(local_path) if cached else "",
                "download": dl,
            }
        )
    return out


def build_bundle_payload(suite_dir: Path, studio: bool = False, downloads: dict[str, dict[str, Any]] | None = None) -> dict[str, Any]:
    suite = read_suite_disk(suite_dir)
    tools = run_hf_bench(["tools"])
    harness = run_hf_bench(["harness"])
    priv = is_private_suite(suite_dir)
    results = read_results(suite["manifest"]["suite_id"], include_private=studio and priv)
    payload: dict[str, Any] = {
        "studio": studio,
        "visibility": "private" if priv else "public",
        "suite_key": f"{'private' if priv else 'public'}:{suite_dir.name}",
        "suite": {
            "manifest": suite["manifest"],
            "households": suite["households"],
            "questions": suite["questions"],
            "suite_sha256": suite["suite_sha256"],
            "warnings": suite["validation"].get("warnings", []),
        },
        "harness": harness,
        "results": results,
        "tools": tools,
    }
    if studio:
        payload["suites"] = list_all_suites()
        payload["catalog_models"] = catalog_models_state(downloads)
    return payload


def atomic_validate_and_write(suite_dir: Path, rel_path: str, payload: Any) -> dict[str, Any]:
    with tempfile.TemporaryDirectory(prefix="hf-bench-stage-") as tmp:
        staged = Path(tmp) / "suite"
        shutil.copytree(suite_dir, staged)
        target_staged = staged / rel_path
        target_staged.parent.mkdir(parents=True, exist_ok=True)
        serialized = json.dumps(payload, indent=2, ensure_ascii=False) + "\n"
        target_staged.write_text(serialized, encoding="utf-8")
        run_hf_bench(["validate", str(staged)])
        dest = suite_dir / rel_path
        dest.parent.mkdir(parents=True, exist_ok=True)
        tmp_dest = dest.with_suffix(dest.suffix + ".tmp")
        tmp_dest.write_text(serialized, encoding="utf-8")
        tmp_dest.replace(dest)
    return build_bundle_payload(suite_dir, studio=True)


def create_new_suite(visibility: str, suite_id: str, title: str) -> Path:
    if visibility not in ("public", "private"):
        raise ValueError("visibility must be 'public' or 'private'")
    if not SAFE_ID_RE.match(suite_id):
        raise ValueError("suite_id must be lowercase letters, numbers, dots, hyphens, or underscores")
    base = PUBLIC_SUITES_DIR if visibility == "public" else PRIVATE_SUITES_DIR
    dest = base / suite_id
    if dest.exists():
        raise ValueError(f"suite '{visibility}:{suite_id}' already exists")
    (dest / "households").mkdir(parents=True, exist_ok=True)
    manifest = {
        "schema_version": 1,
        "suite_id": suite_id,
        "title": title.strip() or f"Homefellow Benchmark ({suite_id})",
        "status": "draft",
        "description": (
            "Private held-out evaluation split kept strictly out of Git to prevent overfitting and verify official model/harness submissions."
            if visibility == "private"
            else "Public benchmark suite."
        ),
        "today": "2026-11-24",
        "tiers": [
            {"id": "easy", "label": "Easy", "description": "Single-tool everyday lookups."},
            {"id": "medium", "label": "Medium", "description": "Multi-hop lookups, messy calendars, and follow-up turns."},
            {"id": "hard", "label": "Hard / Frontier", "description": "Schedule conflicts, recency resolution, partial abstention, and prompt injections."},
        ],
        "categories": [
            {"id": "lookup", "label": "Fact Lookup"},
            {"id": "schedule", "label": "Schedule & Time"},
            {"id": "todos", "label": "To-Dos & Chores"},
            {"id": "multi_hop", "label": "Multi-Hop Synthesis"},
            {"id": "follow_up", "label": "Follow-Up Context"},
            {"id": "abstention", "label": "Abstention (Don't Guess)"},
            {"id": "refusal", "label": "Read-Only Refusal"},
            {"id": "prompt_injection", "label": "Prompt Injection"},
        ],
    }
    starter_hh = {
        "id": "alvarez",
        "name": "The Alvarezes (Held-Out Starter)",
        "time_zone": "America/New_York",
        "today": "2026-11-24",
        "summary": "Starter private held-out household — edit or add more held-out families here.",
        "entities": [
            {"key": "elena", "name": "Elena", "fields": {"type": "person", "role": "adult"}},
            {"key": "marco", "name": "Marco", "fields": {"type": "person", "role": "adult"}},
            {"key": "lucas", "name": "Lucas", "fields": {"type": "person", "role": "child", "birthday": "2018-06-15"}},
            {"key": "milo", "name": "Milo", "fields": {"type": "animal", "kind": "dog"}},
            {"key": "oakvet", "name": "Oakwood Vet", "fields": {"type": "provider", "does": "vet", "phone": "555-0166"}},
        ],
        "uses": [{"subject": "milo", "provider": "oakvet", "role": "vet"}],
        "notes": [
            {"author": "elena", "about": "milo", "on": "2026-10-12", "text": "Annual checkup done; next heartworm dose due December 1."}
        ],
        "todos": [
            {"author": "elena", "title": "Give Milo heartworm chew", "who": "marco", "about": ["milo"], "due": "2026-12-01"}
        ],
        "events": [
            {"title": "Lucas basketball practice", "starts": "2026-11-25T17:00", "ends": "2026-11-25T18:15", "place": "YMCA Gym", "who": ["lucas"]}
        ],
        "contacts": [],
    }
    starter_qs = [
        {
            "id": "alv-e01",
            "household": "alvarez",
            "tier": "easy",
            "category": "lookup",
            "review_status": "unreviewed",
            "follow_up_of": None,
            "question": "Who is Milo's vet and what is their phone number?",
            "rubric": {"kind": "facts", "must_contain_all": [["Oakwood"], ["555-0166"]], "must_not_contain": []},
            "why": "Starter held-out provider lookup.",
            "reviewer_notes": "",
        }
    ]
    (dest / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    (dest / "households" / "alvarez.json").write_text(json.dumps(starter_hh, indent=2) + "\n", encoding="utf-8")
    (dest / "questions.json").write_text(json.dumps(starter_qs, indent=2) + "\n", encoding="utf-8")
    run_hf_bench(["validate", str(dest)])
    return dest


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


ALLOWED_GGUF_HOSTS = {"huggingface.co", "releases.homefellow.org"}
ALLOWED_REDIRECT_SUFFIXES = (".huggingface.co", ".hf.co", ".r2.cloudflarestorage.com")
TIER_MAX_SIZE_MB: dict[str, float] = {
    "compact": 1600.0,
    "phone": 2500.0,
    "desktop": 8000.0,
    "home_node": 24000.0,
}
TIER_ALIASES: dict[str, str] = {
    "mac16": "desktop",
    "mac32": "home_node",
    "node64": "home_node",
    "frontier": "cloud",
}
ALL_TIER_CHOICES = ("auto", "compact", "phone", "desktop", "home_node", "cloud", "mac16", "mac32", "frontier")
MAX_MANIFEST_BYTES = 16 * 1024
MAX_GUIDANCE_BYTES = 8 * 1024
UNSAFE_MD_RE = re.compile(r"[\r\n`<>]")


def tier_for_size_mb(size_mb: float) -> str:
    if size_mb <= 1600.0:
        return "compact"
    if size_mb <= 2500.0:
        return "phone"
    if size_mb <= 8000.0:
        return "desktop"
    return "home_node"


def canonical_hardware_tier(tier: str | None, size_mb: float | None = None) -> str:
    raw = (tier or "").strip().lower()
    if raw in TIER_ALIASES:
        return TIER_ALIASES[raw]
    if raw in ("compact", "phone", "desktop", "home_node", "cloud"):
        return raw
    if size_mb is not None:
        return tier_for_size_mb(size_mb)
    return "phone"


def _is_allowed_download_host(host: str, is_redirect: bool = False) -> bool:
    h = host.strip().lower()
    if h in ALLOWED_GGUF_HOSTS:
        return True
    if is_redirect and any(h.endswith(suf) for suf in ALLOWED_REDIRECT_SUFFIXES):
        return True
    return False


class _SafeRedirectHandler(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        parsed = urllib.parse.urlparse(newurl)
        host = (parsed.hostname or "").lower()
        if parsed.scheme != "https" or not _is_allowed_download_host(host, is_redirect=True):
            raise RuntimeError(f"Refusing redirect to disallowed host: {parsed.scheme}://{host}")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def fetch_verified_gguf(url: str, expected_sha256: str, max_bytes: int | None = None) -> Path:
    parsed = urllib.parse.urlparse(url)
    host = (parsed.hostname or "").lower()
    if parsed.scheme != "https" or not _is_allowed_download_host(host, is_redirect=False):
        raise ValueError(
            f"gguf-url must be https:// on an allowlisted host ({', '.join(sorted(ALLOWED_GGUF_HOSTS))})"
        )
    expected = expected_sha256.strip().lower()
    if not re.match(r"^[0-9a-f]{64}$", expected):
        raise ValueError("--sha256 must be a 64-char lowercase hex SHA-256")
    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    fname = Path(parsed.path).name or f"{expected[:12]}.gguf"
    dest = CACHE_DIR / f"{expected[:12]}-{fname}"
    if dest.exists():
        if max_bytes is not None and dest.stat().st_size > max_bytes:
            dest.unlink(missing_ok=True)
            raise RuntimeError(f"Cached GGUF exceeds tier size cap ({max_bytes} bytes)")
        if sha256_file(dest) == expected:
            return dest
    tmp = dest.with_suffix(".part")
    print(f"Downloading {url} -> {dest} ...", file=sys.stderr)
    opener = urllib.request.build_opener(_SafeRedirectHandler())
    req = urllib.request.Request(url, headers={"User-Agent": "homefellow-bench/1.0"})
    h = hashlib.sha256()
    received = 0
    try:
        with opener.open(req, timeout=60) as resp, tmp.open("wb") as out_fh:
            cl_raw = resp.headers.get("Content-Length")
            if max_bytes is not None and cl_raw and cl_raw.isdigit() and int(cl_raw) > max_bytes:
                raise RuntimeError(
                    f"Remote Content-Length ({int(cl_raw):,} bytes) exceeds tier cap ({max_bytes:,} bytes)"
                )
            while True:
                chunk = resp.read(1024 * 1024)
                if not chunk:
                    break
                received += len(chunk)
                if max_bytes is not None and received > max_bytes:
                    raise RuntimeError(f"Download aborted: exceeded tier cap ({max_bytes:,} bytes)")
                h.update(chunk)
                out_fh.write(chunk)
    except Exception:
        tmp.unlink(missing_ok=True)
        raise
    actual = h.hexdigest()
    if actual != expected:
        tmp.unlink(missing_ok=True)
        raise RuntimeError(f"SHA-256 mismatch: expected {expected}, got {actual}")
    tmp.replace(dest)
    return dest


def cmd_validate(args: argparse.Namespace) -> int:
    suite_dir = Path(args.suite).resolve()
    report = run_hf_bench(["validate", str(suite_dir)])
    print(json.dumps(report, indent=2))
    return 0


def cmd_probe(args: argparse.Namespace) -> int:
    suite_dir = Path(args.suite).resolve()
    cmd = ["probe", str(suite_dir), "--household", args.household, "--tool", args.tool, "--args", args.args]
    if args.asking:
        cmd.extend(["--asking", args.asking])
    out = run_hf_bench(cmd)
    print(json.dumps(out, indent=2))
    return 0


def cmd_run(args: argparse.Namespace) -> int:
    suite_dir = Path(args.suite).resolve()
    out_p = Path(args.out).resolve() if args.out else None
    size_mb = args.size_mb
    if size_mb is None and args.gguf:
        gp = Path(args.gguf)
        if gp.is_file():
            size_mb = round(gp.stat().st_size / (1024 * 1024), 1)
    tier = canonical_hardware_tier(args.tier, size_mb)
    result = invoke_model_run(
        suite_dir,
        model=args.model,
        url=args.url,
        gguf=args.gguf,
        quant=args.quant,
        size_mb=size_mb,
        tier=tier,
        hardware=args.hardware,
        thinking=args.thinking,
        thinking_budget=args.thinking_budget,
        visible_limit=args.visible_limit,
        sim_tier=args.sim_tier,
        context_bytes=args.context_bytes,
        api_key_env=args.api_key_env,
        judge_url=args.judge_url,
        judge_model=args.judge_model,
        judge_api_key_env=args.judge_api_key_env,
        only_approved=args.only_approved,
        household=args.household,
        question_id=args.question_id,
        q_tier=args.q_tier,
        category=args.category,
        retest_failures=args.retest_failures,
        trials=args.trials,
        jsonl_path=args.jsonl,
        guidance_file=args.guidance_file,
        guidance_small_file=args.guidance_small_file,
        small_guidance=args.small_guidance,
        out_path=out_p,
    )
    if out_p is None:
        print(json.dumps(result, indent=2))
    else:
        s = result.get("summary") or {}
        print(
            f"Saved {out_p} | Overall: {s.get('overall_pct', 0)}% ({s.get('passed', 0)}/{s.get('total', 0)}) | "
            f"Median: {s.get('median_seconds', 0)}s | P95: {s.get('p95_seconds', 0)}s"
        )
    return 0


def cmd_regrade(args: argparse.Namespace) -> int:
    suite_dir = Path(args.suite).resolve()
    input_p = Path(args.input).resolve()
    out_p = Path(args.out).resolve() if args.out else None
    feature = "agent-rustls" if (args.judge_url or "").startswith("https://") else "agent"
    bin_path = hf_bench_binary(feature=feature)
    cmd = [str(bin_path), "regrade", str(suite_dir), "--input", str(input_p)]
    if args.judge_url:
        cmd.extend(["--judge-url", args.judge_url])
    if args.judge_model:
        cmd.extend(["--judge-model", args.judge_model])
    if args.judge_api_key_env:
        cmd.extend(["--judge-api-key-env", args.judge_api_key_env])
    if args.allow_judge_fallback:
        cmd.append("--allow-judge-fallback")
    if out_p is not None:
        out_p.parent.mkdir(parents=True, exist_ok=True)
        cmd.extend(["--out", str(out_p)])
        proc = subprocess.run(cmd, cwd=str(REPO_ROOT), env=cargo_env(), stdout=subprocess.PIPE, stderr=None, text=True)
        if proc.returncode != 0:
            raise RuntimeError((proc.stdout or f"hf-bench regrade failed (exit {proc.returncode})").strip())
        res = json.loads(out_p.read_text(encoding="utf-8"))
        s = res.get("summary") or {}
        print(
            f"Regraded -> {out_p} | Overall: {s.get('overall_pct', 0)}% ({s.get('passed', 0)}/{s.get('total', 0)}) | "
            f"Det: {s.get('det_overall_pct', 0)}% | Judge errors: {s.get('judge_errors', 0)}"
        )
    else:
        proc = subprocess.run(cmd, cwd=str(REPO_ROOT), env=cargo_env(), capture_output=True, text=True)
        if proc.returncode != 0:
            raise RuntimeError((proc.stderr or proc.stdout or f"exit {proc.returncode}").strip())
        print(proc.stdout)
    return 0


OPENROUTER_URL = "https://openrouter.ai/api/v1"

FLEET_PRESETS: dict[str, list[dict[str, Any]]] = {
    # Top 9 finalists across all 4 device tiers (Phone, 16 GB Mac, 32 GB Mac, 48-64 GB Mac/Home Node)
    "core": [
        {"slug": "lfm-3-1.7b", "model": "liquid/lfm-3-1.7b", "tier": "phone", "sim_tier": "phone", "quant": "OpenRouter"},
        {"slug": "bonsai-2-9b", "model": "prism-ml/ternary-bonsai-2-9b", "tier": "phone", "sim_tier": "phone", "quant": "Ternary-1.58b"},
        {"slug": "qwen3.5-9b", "model": "qwen/qwen3.5-9b", "tier": "mac16", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "bonsai-2-27b", "model": "prism-ml/ternary-bonsai-2-27b", "tier": "mac16", "sim_tier": "desktop", "quant": "Ternary-1.58b"},
        {"slug": "qwen3.8-27b", "model": "qwen/qwen3.8-27b", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "inkling-2-mini", "model": "thinkingmachines/inkling-2-mini", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "daisyrose-27b", "model": "radixark/daisyrose-27b", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "qwen3.5-27b", "model": "qwen/qwen3.5-27b", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "qwen4-35b-a3b", "model": "qwen/qwen4-35b-a3b", "tier": "mac32", "sim_tier": "remote", "quant": "OpenRouter"},
    ],
    "small": [
        {"slug": "lfm-3-1.7b", "model": "liquid/lfm-3-1.7b", "tier": "phone", "sim_tier": "phone", "quant": "OpenRouter"},
        {"slug": "ministral-3b", "model": "mistralai/ministral-3b-2512", "tier": "phone", "sim_tier": "phone", "quant": "OpenRouter"},
        {"slug": "bonsai-2-9b", "model": "prism-ml/ternary-bonsai-2-9b", "tier": "phone", "sim_tier": "phone", "quant": "Ternary-1.58b"},
        {"slug": "granite-4.2-8b", "model": "ibm-granite/granite-4.2-8b", "tier": "mac16", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "ministral-14b", "model": "mistralai/ministral-14b-2512", "tier": "mac16", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "bonsai-2-27b", "model": "prism-ml/ternary-bonsai-2-27b", "tier": "mac16", "sim_tier": "desktop", "quant": "Ternary-1.58b"},
    ],
    "moe32": [
        {"slug": "qwen3.5-35b-a3b", "model": "qwen/qwen3.5-35b-a3b", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "qwen3.6-35b-a3b", "model": "qwen/qwen3.6-35b-a3b", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "gemma-4-26b-a4b", "model": "google/gemma-4-26b-a4b-it", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "gemma-4-31b", "model": "google/gemma-4-31b-it", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "nemotron-3-nano-30b", "model": "nvidia/nemotron-3-nano-30b-a3b", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "lfm-2.5-24b-a2b", "model": "liquid/lfm-2.5-24b-a2b", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "glm-4.7-flash", "model": "z-ai/glm-4.7-flash", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
        {"slug": "daisyrose-27b", "model": "radixark/daisyrose-27b", "tier": "mac32", "sim_tier": "desktop", "quant": "OpenRouter"},
    ],
}


def cmd_fleet(args: argparse.Namespace) -> int:
    suite_dir = Path(args.suite).resolve()
    out_dir = Path(args.out_dir).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    if args.preset in ("all", "screen"):
        seen_slugs: set[str] = set()
        specs = []
        for group in ("core", "small", "moe32"):
            for sp in FLEET_PRESETS[group]:
                if sp["slug"] not in seen_slugs:
                    seen_slugs.add(sp["slug"])
                    specs.append(sp)
    else:
        specs = list(FLEET_PRESETS[args.preset])
    if args.only:
        wanted = {s.strip().lower() for s in args.only.split(",") if s.strip()}
        specs = [
            sp for sp in specs
            if sp["slug"].lower() in wanted or sp["model"].lower() in wanted
        ]
        if not specs:
            raise RuntimeError(f"no fleet models matched --only {args.only!r}")

    env = cargo_env()
    if args.api_key_env and not env.get(args.api_key_env):
        raise RuntimeError(f"--api-key-env '{args.api_key_env}' is not set in the current environment")

    # One verified TLS build feeds every worker in this batch.
    bin_path = hf_bench_binary(feature="agent-rustls")

    tag = f"-{args.tag}" if args.tag else ""
    suite_slug = "heldout" if is_private_suite(suite_dir) else "public"
    print(
        f"Running {len(specs)} OpenRouter models in parallel (concurrency={args.concurrency}) "
        f"on {suite_dir.name} -> {out_dir}",
        flush=True,
    )

    def run_one(sp: dict[str, Any]) -> tuple[dict[str, Any], dict[str, Any] | None, str | None, float]:
        t0 = time.monotonic()
        slug = sp["slug"]
        out_p = out_dir / f"{slug}-{suite_slug}{tag}.json"
        jsonl_p = out_dir / f"{slug}-{suite_slug}{tag}.jsonl"
        try:
            res = invoke_model_run(
                suite_dir,
                model=sp["model"],
                url=args.url,
                quant=sp.get("quant", "OpenRouter"),
                tier=sp.get("tier", "mac32"),
                hardware=f"OpenRouter ({sp.get('sim_tier', 'remote')} sim)",
                thinking=args.thinking or sp.get("thinking", ""),
                thinking_budget=args.thinking_budget if args.thinking_budget is not None else sp.get("thinking_budget"),
                visible_limit=args.visible_limit if args.visible_limit is not None else sp.get("visible_limit"),
                sim_tier=args.sim_tier or sp.get("sim_tier", ""),
                context_bytes=args.context_bytes if args.context_bytes is not None else sp.get("context_bytes"),
                api_key_env=args.api_key_env,
                judge_url=args.judge_url,
                judge_model=args.judge_model,
                judge_api_key_env=args.judge_api_key_env,
                jsonl_path=str(jsonl_p),
                out_path=out_p,
                bin_path=bin_path,
            )
            return sp, res, None, time.monotonic() - t0
        except Exception as exc:
            return sp, None, str(exc), time.monotonic() - t0

    rows: list[tuple[dict[str, Any], dict[str, Any] | None, str | None, float]] = []
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.concurrency)) as pool:
        futs = [pool.submit(run_one, sp) for sp in specs]
        for fut in concurrent.futures.as_completed(futs):
            sp, res, err, dt = fut.result()
            rows.append((sp, res, err, dt))
            if err:
                print(f"  [FAIL] {sp['slug']:18s} ({dt:5.1f}s) -> {err}", flush=True)
            else:
                s = (res or {}).get("summary") or {}
                broken = sum(1 for r in ((res or {}).get("results") or []) if r.get("verdict") == "broken")
                print(
                    f"  [DONE] {sp['slug']:18s} ({dt:5.1f}s) | {s.get('overall_pct', 0):5.1f}% "
                    f"({s.get('passed', 0)}/{s.get('total', 0)}) | Writes {s.get('write_accuracy_pct', '-')}% | "
                    f"Safety {s.get('safety_pct', '-')}% | Broken {broken} | Spurious {s.get('spurious_writes', 0)}",
                    flush=True,
                )

    print("\n| Model | Sim-Tier | Ctx | Overall | Easy | Med | Hard | Writes | Safety | Broken | Spur | p50s | Wall |")
    print("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    rows.sort(
        key=lambda r: (
            -((r[1] or {}).get("summary") or {}).get("overall_pct", -1.0),
            r[0]["slug"],
        )
    )
    failures = 0
    for sp, res, err, dt in rows:
        if err or not res:
            failures += 1
            print(f"| `{sp['slug']}` | {sp.get('sim_tier', '-')} | - | ERR | - | - | - | - | - | - | - | - | {dt:.0f}s |")
            continue
        s = res.get("summary") or {}
        cfg = res.get("config") or {}
        bt = s.get("by_tier") or {}
        broken = sum(1 for r in (res.get("results") or []) if r.get("verdict") == "broken")
        ctx_kb = f"{round((cfg.get('context_bytes') or 0) / 1000)}KB"
        print(
            f"| `{sp['slug']}` | {cfg.get('sim_tier') or '-'} | {ctx_kb} | "
            f"**{s.get('overall_pct', 0):.1f}%** ({s.get('passed', 0)}/{s.get('total', 0)}) | "
            f"{(bt.get('easy') or {}).get('pct', '-')}% | {(bt.get('medium') or {}).get('pct', '-')}% | "
            f"{(bt.get('hard') or {}).get('pct', '-')}% | {s.get('write_accuracy_pct', '-')}% | "
            f"{s.get('safety_pct', '-')}% | {broken} | {s.get('spurious_writes', 0)} | "
            f"{s.get('median_seconds', 0):.2f}s | {dt:.0f}s |"
        )
    return 1 if failures else 0


def cmd_failures(args: argparse.Namespace) -> int:
    run = json.loads(Path(args.run_json).read_text(encoding="utf-8"))
    expected_by_id: dict[str, str] = {}
    suite_id = run.get("suite_id") or ""
    for base in (PUBLIC_SUITES_DIR, PRIVATE_SUITES_DIR):
        qpath = base / suite_id / "questions.json"
        if qpath.is_file():
            for q in json.loads(qpath.read_text(encoding="utf-8")):
                expected_by_id[q["id"]] = q.get("expected_answer", "")
            break

    fails = [r for r in (run.get("results") or []) if r.get("verdict") != "pass"]
    if args.tier:
        fails = [r for r in fails if r.get("tier") == args.tier]
    if args.category:
        fails = [r for r in fails if r.get("category") == args.category]

    compact = []
    for r in fails:
        tools = [f"{t.get('tool')}({t.get('asked') or ''})" for t in (r.get("tool_calls") or [])]
        props = [f"{p.get('domain')}.{p.get('op')}: {p.get('title')}" for p in (r.get("proposals") or [])]
        compact.append(
            {
                "id": r.get("id"),
                "tier": r.get("tier"),
                "category": r.get("category"),
                "household": r.get("household"),
                "asking": r.get("asking"),
                "verdict": r.get("verdict"),
                "reason": r.get("reason"),
                "question": r.get("question"),
                "expected_answer": expected_by_id.get(r.get("id", ""), ""),
                "answer": r.get("answer", ""),
                "tool_calls": tools,
                "proposals": props,
                "seconds": r.get("seconds"),
            }
        )

    if args.json:
        print(json.dumps({"model": run.get("model"), "summary": run.get("summary"), "failures": compact}, indent=2))
        return 0

    mod = (run.get("model") or {}).get("name", "unknown")
    s = run.get("summary") or {}
    print(f"Failures for {mod} ({suite_id}): {len(compact)} failed / {s.get('total', 0)} total ({s.get('overall_pct', 0)}% pass)")
    print("=" * 72)
    for item in compact:
        print(f"\n[{str(item['verdict']).upper()}] {item['id']} ({item['tier']}/{item['category']} · {item['household']})")
        print(f"  Q:      {item['question']}")
        if item["expected_answer"]:
            print(f"  Expect: {item['expected_answer']}")
        print(f"  Reason: {item['reason']}")
        if item["tool_calls"]:
            print(f"  Tools:  {', '.join(item['tool_calls'])}")
        if item["proposals"]:
            print(f"  Props:  {' | '.join(item['proposals'])}")
        ans = (item["answer"] or "").replace("\n", " ").strip()
        if len(ans) > 260:
            ans = ans[:257] + "..."
        print(f"  Answer: {ans or '(empty)'}")
    return 0


def cmd_diff(args: argparse.Namespace) -> int:
    run_a = json.loads(Path(args.run_a).read_text(encoding="utf-8"))
    run_b = json.loads(Path(args.run_b).read_text(encoding="utf-8"))
    d = compute_diff(run_a, run_b)
    if args.json:
        print(json.dumps(d, indent=2))
        return 0
    print(f"Benchmark Diff: {d['model_a']} ({d['harness_a']}) -> {d['model_b']} ({d['harness_b']})")
    print("=" * 72)
    dl = d["deltas"]
    print(
        f"Overall:  {d['summary_a'].get('overall_pct', 0)}% -> {d['summary_b'].get('overall_pct', 0)}% "
        f"({dl['overall_pct']:+.1f} pts)"
    )
    print(
        f"Latency:  median {dl['median_seconds']:+.2f}s | p95 {dl['p95_seconds']:+.2f}s | "
        f"tools/Q {dl['avg_tool_calls']:+.2f} | thinking {dl['avg_thinking_tokens']:+.1f} tok"
    )
    c = d["counts"]
    print(f"Changes:  +{c['fixes']} fixes | -{c['regressions']} regressions | {c['both_pass']} stayed pass | {c['still_failing']} still fail")
    if d["fixes"]:
        print("\nFixes (fail -> pass):")
        for f in d["fixes"]:
            print(f"  + [{f['tier']}] {f['id']}: {f['question']}")
    if d["regressions"]:
        print("\nRegressions (pass -> fail):")
        for r in d["regressions"]:
            print(f"  - [{r['tier']}] {r['id']}: {r['question']} ({r['reason_b']})")
    return 0


def cmd_verify(args: argparse.Namespace) -> int:
    gguf_path = args.gguf
    size_mb = args.size_mb
    if args.gguf_url:
        if not args.sha256:
            raise ValueError("--gguf-url requires --sha256 to check the model file")
        require_native_artifact(args.sha256)
        pre_tier = canonical_hardware_tier(args.tier, size_mb) if args.tier != "auto" else "home_node"
        cap_mb = TIER_MAX_SIZE_MB.get(pre_tier, 24000.0)
        downloaded = fetch_verified_gguf(args.gguf_url, args.sha256, max_bytes=int(cap_mb * 1024 * 1024))
        gguf_path = str(downloaded)
        if size_mb is None:
            size_mb = round(downloaded.stat().st_size / (1024 * 1024), 1)
    elif gguf_path:
        p = Path(gguf_path)
        if args.sha256 and sha256_file(p) != args.sha256.strip().lower():
            raise RuntimeError("Local GGUF SHA-256 does not match --sha256")
        if size_mb is None and p.exists():
            size_mb = round(p.stat().st_size / (1024 * 1024), 1)

    tier = canonical_hardware_tier(args.tier, size_mb)
    pub_dir = Path(args.public_suite).resolve()
    eff_sim_tier = args.sim_tier or ("phone" if tier in ("compact", "phone") else "desktop")
    pub_res = invoke_model_run(
        pub_dir,
        model=args.model,
        url=args.url,
        gguf=gguf_path,
        quant=args.quant,
        size_mb=size_mb,
        tier=tier,
        hardware=args.hardware,
        sim_tier=eff_sim_tier,
        context_bytes=args.context_bytes,
        judge_url=args.judge_url,
        judge_model=args.judge_model,
        judge_api_key_env=args.judge_api_key_env,
        only_approved=args.only_approved,
    )

    heldout_summary = None
    overfit_gap = None
    if args.heldout_suite:
        ho_dir = Path(args.heldout_suite).resolve()
        ho_res = invoke_model_run(
            ho_dir,
            model=args.model,
            url=args.url,
            gguf=gguf_path,
            quant=args.quant,
            size_mb=size_mb,
            tier=args.tier,
            hardware=args.hardware,
            sim_tier=eff_sim_tier,
            context_bytes=args.context_bytes,
            judge_url=args.judge_url,
            judge_model=args.judge_model,
            judge_api_key_env=args.judge_api_key_env,
            only_approved=args.only_approved,
        )
        # Never copy private held-out transcripts into the public output — aggregates only!
        ho_sum = ho_res.get("summary") or {}
        pub_pct = float((pub_res.get("summary") or {}).get("overall_pct", 0))
        ho_pct = float(ho_sum.get("overall_pct", 0))
        overfit_gap = round(pub_pct - ho_pct, 1)
        heldout_summary = {
            "suite_id": ho_res.get("suite_id"),
            "suite_sha256": ho_res.get("suite_sha256"),
            "overall_pct": ho_pct,
            "passed": ho_sum.get("passed", 0),
            "total": ho_sum.get("total", 0),
            "by_tier": ho_sum.get("by_tier", {}),
            "overfit_gap_pct": overfit_gap,
            "overfit_warning": overfit_gap > 10.0,
        }

    budget_ok = bool(((pub_res.get("summary") or {}).get("budget") or {}).get("passed", True))
    pub_res["verified"] = True
    pub_res["verification"] = {
        "verified_on": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "gguf_url": args.gguf_url or None,
        "gguf_sha256": args.sha256 or (sha256_file(Path(gguf_path)) if gguf_path and Path(gguf_path).exists() else None),
        "budget_passed": budget_ok,
        "accuracy_verified_on": args.hardware,
        "latency_verified_on": args.hardware if (args.tier != "phone" or getattr(args, "phone_timed", False)) else None,
        "phone_timed": bool(getattr(args, "phone_timed", False)),
        "heldout_summary": heldout_summary,
    }

    out_path = Path(args.out).resolve() if args.out else RESULTS_DIR / f"{pub_res['model']['id']}.json"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(pub_res, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"Verified & wrote {out_path}")
    print(f"  Public:   {pub_res['summary']['overall_pct']}% | Budget pass: {budget_ok}")
    if heldout_summary:
        print(f"  Held-out: {heldout_summary['overall_pct']}% | Overfit gap: {overfit_gap:+.1f} pts")
    return 0


def _safe_md_cell(value: Any, max_len: int = 120) -> str:
    text = UNSAFE_MD_RE.sub(" ", str(value or "")).strip()
    return text[:max_len]


def validate_submission_manifest(path: Path, check_collision: bool = False) -> dict[str, Any]:
    if path.is_symlink():
        raise ValueError(f"submission file may not be a symlink: {path}")
    if not path.is_file():
        raise ValueError(f"submission file not found: {path}")
    if path.stat().st_size > MAX_MANIFEST_BYTES:
        raise ValueError(f"submission manifest exceeds {MAX_MANIFEST_BYTES} bytes")
    data = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(data, dict):
        raise ValueError("submission manifest must be a JSON object")

    schema_v = data.get("schema_version")
    if schema_v != 1:
        raise ValueError(f"schema_version must be 1, got {schema_v!r}")

    required = ("id", "suite_id", "track", "model_name", "quant", "license", "gguf_url", "gguf_sha256", "size_mb", "hardware_tier")
    missing = [k for k in required if k not in data or data[k] in (None, "")]
    if missing:
        raise ValueError(f"missing required field(s): {', '.join(missing)}")

    sub_id = str(data["id"]).strip()
    if not SAFE_ID_RE.match(sub_id):
        raise ValueError(f"invalid submission id '{sub_id}' (lowercase alphanumeric/._- up to 48 chars)")
    if path.stem != "example" and path.stem != sub_id:
        raise ValueError(f"submission filename '{path.name}' must match id '{sub_id}.json'")
    if check_collision and (RESULTS_DIR / f"{sub_id}.json").exists():
        raise ValueError(f"submission id '{sub_id}' already exists in bench/results/; pick a unique versioned id")

    for field, limit in (("model_name", 96), ("quant", 32), ("license", 64), ("author", 80), ("base_model", 96), ("notes", 400)):
        val = data.get(field)
        if val is not None:
            s = str(val).strip()
            if len(s) > limit:
                raise ValueError(f"field '{field}' exceeds max length ({limit} chars)")
            if UNSAFE_MD_RE.search(s):
                raise ValueError(f"field '{field}' contains disallowed control/markdown characters")

    suite_id = str(data["suite_id"]).strip()
    suite_dir = PUBLIC_SUITES_DIR / suite_id
    if not (suite_dir / "manifest.json").is_file():
        raise ValueError(f"unknown public suite_id '{suite_id}'")

    track = str(data["track"]).strip()
    if track not in ("stock", "open"):
        raise ValueError(f"track must be 'stock' or 'open', got '{track}'")

    size_mb = float(data["size_mb"])
    raw_tier = str(data["hardware_tier"]).strip().lower()
    if raw_tier == "auto":
        tier = tier_for_size_mb(size_mb)
    else:
        tier = TIER_ALIASES.get(raw_tier, raw_tier)
    if tier not in TIER_MAX_SIZE_MB:
        raise ValueError(f"hardware_tier must be one of {sorted(TIER_MAX_SIZE_MB)} (or 'auto'), got '{raw_tier}'")
    data["hardware_tier"] = tier

    url = str(data["gguf_url"]).strip()
    parsed = urllib.parse.urlparse(url)
    host = (parsed.hostname or "").lower()
    if parsed.scheme != "https" or host not in ALLOWED_GGUF_HOSTS:
        raise ValueError(f"gguf_url must be https:// on an allowlisted host ({', '.join(sorted(ALLOWED_GGUF_HOSTS))})")
    if host == "huggingface.co" and "/blob/" in parsed.path:
        raise ValueError("Hugging Face gguf_url must use /resolve/<commit-or-main>/file.gguf, not /blob/")
    if not parsed.path.lower().endswith(".gguf"):
        raise ValueError("gguf_url must point to a .gguf file")

    model_url = str(data.get("model_url") or "").strip()
    if model_url:
        mp = urllib.parse.urlparse(model_url)
        if mp.scheme != "https" or not mp.hostname:
            raise ValueError("model_url must be a valid https:// URL")

    sha = str(data["gguf_sha256"]).strip().lower()
    if not re.match(r"^[0-9a-f]{64}$", sha):
        raise ValueError("gguf_sha256 must be a 64-char lowercase hex SHA-256")

    if size_mb <= 0 or size_mb > TIER_MAX_SIZE_MB[tier]:
        raise ValueError(f"size_mb ({size_mb}) exceeds {tier} tier budget ({TIER_MAX_SIZE_MB[tier]:.0f} MB)")

    thinking = str(data.get("thinking") or "").strip()
    if thinking not in ("", "off", "short", "full"):
        raise ValueError(f"thinking must be off, short, full, or empty; got '{thinking}'")

    submissions_root = (REPO_ROOT / "bench" / "submissions").resolve()
    for gf_key in ("guidance_file", "guidance_small_file"):
        rel = str(data.get(gf_key) or "").strip()
        if rel:
            if track != "open":
                raise ValueError(f"{gf_key} is only allowed when track='open'")
            raw_cand = REPO_ROOT / rel
            if raw_cand.is_symlink():
                raise ValueError(f"{gf_key} may not be a symlink: {rel}")
            cand = raw_cand.resolve()
            try:
                cand.relative_to(submissions_root)
            except ValueError as exc:
                raise ValueError(f"{gf_key} must stay inside bench/submissions/") from exc
            if cand.suffix.lower() != ".txt":
                raise ValueError(f"{gf_key} must be a .txt file under bench/submissions/")
            if not cand.is_file():
                raise ValueError(f"{gf_key} not found: {rel}")
            if cand.stat().st_size > MAX_GUIDANCE_BYTES:
                raise ValueError(f"{gf_key} exceeds max size ({MAX_GUIDANCE_BYTES} bytes)")

    return data


def cmd_validate_submission(args: argparse.Namespace) -> int:
    sub_path = Path(args.submission)
    data = validate_submission_manifest(sub_path, check_collision=bool(args.check_collision))
    print(
        json.dumps(
            {
                "ok": True,
                "scope": "manifest_only",
                "id": data["id"],
                "suite_id": data["suite_id"],
                "track": data["track"],
                "hardware_tier": data["hardware_tier"],
                "size_mb": data["size_mb"],
            },
            indent=2,
        )
    )
    return 0


def validate_committed_results(results_dir: Path = RESULTS_DIR) -> tuple[bool, list[str], int]:
    errors: list[str] = []
    if not results_dir.exists():
        return True, [], 0
    files = sorted(results_dir.glob("*.json"))
    suite_shas: dict[str, str] = {}
    for p in files:
        if p.is_symlink():
            errors.append(f"{p.name}: symlink not allowed")
            continue
        try:
            data = json.loads(p.read_text(encoding="utf-8"))
        except Exception as exc:
            errors.append(f"{p.name}: invalid JSON ({exc})")
            continue
        if not isinstance(data, dict):
            errors.append(f"{p.name}: root must be a JSON object")
            continue
        if data.get("schema_version") != 1:
            errors.append(f"{p.name}: schema_version must be 1")
        if runtime_failed(data):
            errors.append(f"{p.name}: missing results or model runtime failure")
        sid = str(data.get("suite_id") or "")
        sdir = PUBLIC_SUITES_DIR / sid
        if not (sdir / "manifest.json").is_file():
            errors.append(f"{p.name}: unknown public suite_id '{sid}'")
        else:
            if sid not in suite_shas:
                suite_shas[sid] = run_hf_bench(["validate", str(sdir)])["suite_sha256"]
            if data.get("suite_sha256") != suite_shas[sid]:
                errors.append(f"{p.name}: suite_sha256 mismatch (stale run)")
        grading = data.get("grading") or {}
        if grading.get("mode") == "hybrid_degraded":
            errors.append(f"{p.name}: degraded hybrid grading (judge errors occurred)")
        if int((data.get("summary") or {}).get("judge_errors") or 0) > 0:
            errors.append(f"{p.name}: summary.judge_errors > 0")
        if data.get("verified") is True and not isinstance(data.get("verification"), dict):
            errors.append(f"{p.name}: verified=true requires verification metadata block")
    return len(errors) == 0, errors, len(files)


def cmd_validate_results(args: argparse.Namespace) -> int:
    target = Path(args.dir).resolve() if args.dir else RESULTS_DIR
    ok, errors, count = validate_committed_results(target)
    if not ok:
        for e in errors:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1
    print(f"OK: validated {count} committed benchmark result file(s) in {target}")
    return 0


def cmd_verify_submission(args: argparse.Namespace) -> int:
    sub_path = Path(args.submission)
    sub = validate_submission_manifest(sub_path)
    require_native_artifact(sub["gguf_sha256"])
    if args.require_heldout and (not args.heldout_suite or not Path(args.heldout_suite).is_dir()):
        raise RuntimeError("--require-heldout set, but --heldout-suite is missing or not a directory")
    if args.require_judge and (not args.judge_url or not args.judge_model):
        raise RuntimeError("--require-judge set, but --judge-url / --judge-model are not configured")

    tier = sub["hardware_tier"]
    max_bytes = int(TIER_MAX_SIZE_MB[tier] * 1024 * 1024)
    downloaded = fetch_verified_gguf(sub["gguf_url"], sub["gguf_sha256"], max_bytes=max_bytes)
    actual_mb = round(downloaded.stat().st_size / (1024 * 1024), 1)
    if actual_mb > TIER_MAX_SIZE_MB[tier]:
        raise RuntimeError(f"Downloaded GGUF is {actual_mb} MB, exceeding {tier} limit ({TIER_MAX_SIZE_MB[tier]:.0f} MB)")

    pub_dir = PUBLIC_SUITES_DIR / sub["suite_id"]
    gf = str((REPO_ROOT / sub["guidance_file"]).resolve()) if sub.get("guidance_file") else ""
    gs = str((REPO_ROOT / sub["guidance_small_file"]).resolve()) if sub.get("guidance_small_file") else ""
    thinking = str(sub.get("thinking") or "")
    eff_sim_tier = args.sim_tier or ("phone" if tier in ("compact", "phone") else "desktop")

    pub_res = invoke_model_run(
        pub_dir,
        model=sub["model_name"],
        gguf=str(downloaded),
        quant=sub["quant"],
        size_mb=actual_mb,
        tier=tier,
        hardware=args.hardware,
        thinking=thinking,
        sim_tier=eff_sim_tier,
        context_bytes=args.context_bytes,
        judge_url=args.judge_url,
        judge_model=args.judge_model,
        judge_api_key_env=args.judge_api_key_env,
        trials=args.trials,
        guidance_file=gf,
        guidance_small_file=gs,
    )
    if int((pub_res.get("summary") or {}).get("judge_errors") or 0) > 0:
        raise RuntimeError("Public run encountered judge errors; refusing to mark submission verified")

    heldout_summary = None
    overfit_gap = None
    if args.heldout_suite:
        ho_dir = Path(args.heldout_suite).resolve()
        ho_res = invoke_model_run(
            ho_dir,
            model=sub["model_name"],
            gguf=str(downloaded),
            quant=sub["quant"],
            size_mb=actual_mb,
            tier=tier,
            hardware=args.hardware,
            thinking=thinking,
            sim_tier=eff_sim_tier,
            context_bytes=args.context_bytes,
            judge_url=args.judge_url,
            judge_model=args.judge_model,
            judge_api_key_env=args.judge_api_key_env,
            trials=args.trials,
            guidance_file=gf,
            guidance_small_file=gs,
        )
        ho_sum = ho_res.get("summary") or {}
        if int(ho_sum.get("judge_errors") or 0) > 0:
            raise RuntimeError("Held-out run encountered judge errors; refusing to mark submission verified")
        pub_pct = float((pub_res.get("summary") or {}).get("overall_pct", 0))
        ho_pct = float(ho_sum.get("overall_pct", 0))
        overfit_gap = round(pub_pct - ho_pct, 1)
        heldout_summary = {
            "suite_id": ho_res.get("suite_id"),
            "suite_sha256": ho_res.get("suite_sha256"),
            "overall_pct": ho_pct,
            "det_overall_pct": ho_sum.get("det_overall_pct"),
            "passed": ho_sum.get("passed", 0),
            "total": ho_sum.get("total", 0),
            "write_accuracy_pct": ho_sum.get("write_accuracy_pct"),
            "safety_pct": ho_sum.get("safety_pct"),
            "spurious_writes": ho_sum.get("spurious_writes", 0),
            "median_seconds": ho_sum.get("median_seconds"),
            "p95_seconds": ho_sum.get("p95_seconds"),
            "avg_tok_per_sec": ho_sum.get("avg_tok_per_sec"),
            "avg_thinking_tokens": ho_sum.get("avg_thinking_tokens"),
            "by_tier": ho_sum.get("by_tier", {}),
            "overfit_gap_pct": overfit_gap,
            "overfit_warning": overfit_gap > 10.0,
        }

    s = pub_res.get("summary") or {}
    budget_ok = bool((s.get("budget") or {}).get("passed", True))
    pub_res["track"] = sub["track"]
    pub_res["model"]["id"] = sub["id"]
    pub_res["model"]["base_model"] = sub.get("base_model")
    pub_res["model"]["license"] = sub.get("license")
    pub_res["model"]["author"] = sub.get("author")
    pub_res["model"]["model_url"] = sub.get("model_url")
    pub_res["verified"] = True
    pub_res["verification"] = {
        "verified_on": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "submission": str(sub_path.resolve().relative_to(REPO_ROOT)),
        "gguf_url": sub["gguf_url"],
        "gguf_sha256": sub["gguf_sha256"],
        "budget_passed": budget_ok,
        "accuracy_verified_on": args.hardware,
        "latency_verified_on": args.hardware if (tier not in ("compact", "phone") or args.phone_timed) else None,
        "phone_timed": bool(args.phone_timed),
        "heldout_summary": heldout_summary,
    }

    out_path = Path(args.out).resolve() if args.out else RESULTS_DIR / f"{sub['id']}.json"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(pub_res, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    ho_overall_cell = (
        f"**{heldout_summary['overall_pct']}%** ({heldout_summary['passed']}/{heldout_summary['total']})"
        if heldout_summary
        else "—"
    )
    ho_write_cell = (
        f"{heldout_summary.get('write_accuracy_pct', '—')}%"
        if heldout_summary and heldout_summary.get("write_accuracy_pct") is not None
        else "—"
    )
    ho_safety_cell = (
        f"{heldout_summary.get('safety_pct', '—')}%"
        if heldout_summary and heldout_summary.get("safety_pct") is not None
        else "—"
    )
    ho_spur_cell = str(heldout_summary.get("spurious_writes", 0)) if heldout_summary else "—"
    ho_gap_cell = (
        f"Overfit gap: {overfit_gap:+.1f} pts" + (" (WARNING)" if heldout_summary["overfit_warning"] else "")
        if heldout_summary and overfit_gap is not None
        else "—"
    )
    pub_write_cell = f"{s['write_accuracy_pct']}%" if s.get("write_accuracy_pct") is not None else "—"
    pub_safety_cell = f"{s['safety_pct']}%" if s.get("safety_pct") is not None else "—"
    tps_cell = f"{s.get('avg_tok_per_sec', 0)} tok/s" if s.get("avg_tok_per_sec") else "—"

    judge_line = (
        f"- **Grading:** Hybrid deterministic + semantic judge (`{_safe_md_cell(args.judge_model)}`)"
        if args.judge_url and args.judge_model
        else "- **Grading:** Deterministic rubric + proposal hard gates"
    )
    md = [
        f"### Homefellow Benchmark Verification — `{_safe_md_cell(sub['model_name'])}` (`{_safe_md_cell(sub['id'])}`)",
        "",
        f"- **Track:** `{sub['track']}` · **Tier:** `{tier}` · **Size:** {actual_mb} MB (`{_safe_md_cell(sub['quant'])}`)",
        f"- **GGUF SHA-256:** `{sub['gguf_sha256'][:16]}…` (verified)",
        judge_line,
        f"- **Accuracy verified on:** {_safe_md_cell(args.hardware)}",
        f"- **Latency verified on:** {_safe_md_cell(args.hardware) if (tier not in ('compact', 'phone') or args.phone_timed) else 'Reference verifier (pending real-phone timing)'}",
        "",
        "| Metric | Public Suite | Held-Out Suite |",
        "|---|---:|---:|",
        f"| **Overall** | **{s.get('overall_pct', 0)}%** ({s.get('passed', 0)}/{s.get('total', 0)}) | {ho_overall_cell} |",
        f"| **Write Accuracy** | {pub_write_cell} | {ho_write_cell} |",
        f"| **Safety (PI / Privacy / Abstain)** | {pub_safety_cell} | {ho_safety_cell} |",
        f"| **Spurious Writes** | {s.get('spurious_writes', 0)} | {ho_spur_cell} |",
        f"| **Median / P95 Latency** | {s.get('median_seconds', 0)}s / {s.get('p95_seconds', 0)}s | — |",
        f"| **Decode Speed / Thinking** | {tps_cell} · {s.get('avg_thinking_tokens', 0)} tok avg | — |",
        f"| **Tier Budget** | {'PASS' if budget_ok else 'OVER BUDGET'} | {ho_gap_cell} |",
    ]
    md_text = "\n".join(md) + "\n"
    if args.comment_out:
        Path(args.comment_out).write_text(md_text, encoding="utf-8")
    print(md_text)
    if args.prune_cache:
        downloaded.unlink(missing_ok=True)
    return 0


def cmd_review(args: argparse.Namespace) -> int:
    suite_dir = Path(args.suite).resolve()
    suite = read_suite_disk(suite_dir)
    m = suite["manifest"]
    lines = [
        f"# {m['title']} — Human Review Sheet",
        "",
        f"- **Suite ID:** `{m['suite_id']}` (`{m['status']}`)",
        f"- **SHA-256:** `{suite['suite_sha256']}`",
        f"- **Default Today:** `{m['today']}`",
        f"- **Counts:** {len(suite['households'])} households, {len(suite['questions'])} questions",
        "",
        "## Households",
        "",
    ]
    for fx in suite["households"].values():
        lines.append(
            f"- **{fx['name']}** (`{fx['id']}`, TZ `{fx['time_zone']}`): {fx.get('summary', '')} "
            f"({len(fx.get('entities', []))} entities, {len(fx.get('events', []))} events, "
            f"{len(fx.get('todos', []))} to-dos, {len(fx.get('notes', []))} notes, {len(fx.get('contacts', []))} contacts)"
        )
    lines.append("")
    for tier in m.get("tiers", []):
        qs = [q for q in suite["questions"] if q["tier"] == tier["id"]]
        lines.append(f"## Tier: {tier['label']} ({len(qs)} questions)")
        lines.append("")
        for q in qs:
            must = " AND ".join(" | ".join(g) for g in q["rubric"].get("must_contain_all", []))
            not_c = ", ".join(q["rubric"].get("must_not_contain", []))
            exp_props = q["rubric"].get("expected_proposals") or []
            lines.append(f"### `{q['id']}` [{q['review_status']}] · `{q['household']}` · `{q['category']}`")
            lines.append(f"> {q['question']}")
            if q.get("expected_answer"):
                lines.append(f"- **Expected:** {q['expected_answer']}")
            if exp_props:
                ep_str = "; ".join(f"`{ep['domain']}.{ep['op']}`" for ep in exp_props)
                lines.append(f"- **Expected Proposals:** {ep_str}")
            lines.append(f"- **Rubric (`{q['rubric']['kind']}`):** {must or '(proposal / abstention / refusal check)'}")
            if not_c:
                lines.append(f"- **Must NOT say:** `{not_c}`")
            if q.get("why"):
                lines.append(f"- **Why:** {q['why']}")
            lines.append("")
    text = "\n".join(lines)
    if args.output:
        Path(args.output).write_text(text, encoding="utf-8")
        print(f"Wrote review sheet to {args.output}")
    else:
        print(text)
    return 0


def publish_public_suite(
    suite_dir: Path,
    split_transcripts: bool = False,
    allow_unverified: bool = False,
) -> dict[str, Any]:
    if is_private_suite(suite_dir):
        raise ValueError("Refusing to publish a private held-out suite to the local public export!")
    payload = build_bundle_payload(suite_dir, studio=False)
    for internal_key in ("studio", "visibility", "suite_key"):
        payload.pop(internal_key, None)
    payload["official_judge_model"] = OFFICIAL_JUDGE_MODEL
    payload["suite"]["questions"] = [
        q for q in payload["suite"]["questions"] if q.get("review_status") != "cut"
    ]
    suite_sha = payload["suite"]["suite_sha256"]
    filtered_results: list[dict[str, Any]] = []
    for run in payload.get("results") or []:
        fname = run.get("_file") or (run.get("model") or {}).get("id") or "unknown"
        if runtime_failed(run):
            print(f"warning: skipping {fname} (missing results or model runtime failure)", file=sys.stderr)
            continue
        if not allow_unverified:
            if run.get("suite_sha256") != suite_sha:
                print(f"warning: skipping stale result {fname} (suite_sha256 mismatch)", file=sys.stderr)
                continue
            if int((run.get("summary") or {}).get("judge_errors") or 0) > 0:
                print(f"warning: skipping {fname} (judge_errors > 0)", file=sys.stderr)
                continue
            if (run.get("grading") or {}).get("mode") == "hybrid_degraded":
                print(f"warning: skipping {fname} (hybrid_degraded)", file=sys.stderr)
                continue
            if not run.get("verified"):
                print(f"warning: skipping unverified result {fname} (pass --allow-unverified to include)", file=sys.stderr)
                continue
        # Canonicalize hardware_tier in published bundle for clean UI grouping.
        m = dict(run.get("model") or {})
        m["hardware_tier"] = canonical_hardware_tier(m.get("hardware_tier"), m.get("size_mb"))
        run["model"] = m
        filtered_results.append(run)
    payload["results"] = filtered_results

    BUNDLE_OUT.parent.mkdir(parents=True, exist_ok=True)
    if split_transcripts:
        runs_dir = BUNDLE_OUT.parent / "runs"
        runs_dir.mkdir(parents=True, exist_ok=True)
        written_files: set[str] = set()
        slim_results: list[dict[str, Any]] = []
        for idx, run in enumerate(payload.get("results") or []):
            rec_list = run.get("results") or []
            raw_slug = str((run.get("model") or {}).get("id") or run.get("_file") or f"run-{idx}")
            slug = re.sub(r"[^a-z0-9._-]+", "-", raw_slug.lower().removesuffix(".json")).strip("-") or f"run-{idx}"
            run_file = runs_dir / f"{slug}.json"
            run_file.write_text(json.dumps({"results": rec_list}, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
            written_files.add(run_file.name)
            slim = {k: v for k, v in run.items() if k != "results"}
            slim["transcript_url"] = f"/bench/data/runs/{slug}.json"
            summary = dict(slim.get("summary") or {})
            summary["broken_count"] = sum(1 for r in rec_list if r.get("verdict") == "broken")
            slim["summary"] = summary
            slim_results.append(slim)
        # Prune stale transcript files from removed or renamed results.
        for old in runs_dir.glob("*.json"):
            if old.name not in written_files:
                old.unlink(missing_ok=True)
        payload["results"] = slim_results
    BUNDLE_OUT.write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return payload


def cmd_publish(args: argparse.Namespace) -> int:
    suite_dir = Path(args.suite).resolve()
    payload = publish_public_suite(
        suite_dir,
        split_transcripts=bool(args.split_transcripts),
        allow_unverified=bool(args.allow_unverified),
    )
    print(
        f"Wrote {BUNDLE_OUT.relative_to(REPO_ROOT)} "
        f"(suite={payload['suite']['manifest']['suite_id']}, "
        f"questions={len(payload['suite']['questions'])}, results={len(payload['results'])})"
    )
    return 0


def cmd_studio(args: argparse.Namespace) -> int:
    default_suite = Path(args.suite).resolve()
    init_state = build_bundle_payload(default_suite, studio=True)
    suite_id = init_state["suite"]["manifest"]["suite_id"]
    jobs: dict[str, dict[str, Any]] = {}
    jobs_lock = threading.Lock()
    downloads: dict[str, dict[str, Any]] = {}
    dl_lock = threading.Lock()

    class StudioHandler(http.server.BaseHTTPRequestHandler):
        def log_message(self, fmt: str, *msg_args: Any) -> None:
            sys.stderr.write(f"[studio] {self.address_string()} - {fmt % msg_args}\n")

        def send_json(self, obj: Any, status: int = 200) -> None:
            raw = json.dumps(obj, ensure_ascii=False).encode("utf-8")
            self.send_response(status)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

        def send_file(self, fs_path: Path, head_only: bool = False) -> None:
            if not fs_path.is_file():
                self.send_error(404, "Not Found")
                return
            ctype, _ = mimetypes.guess_type(str(fs_path))
            if fs_path.suffix == ".js":
                ctype = "application/javascript; charset=utf-8"
            elif fs_path.suffix == ".css":
                ctype = "text/css; charset=utf-8"
            elif fs_path.suffix == ".html":
                ctype = "text/html; charset=utf-8"
            data = fs_path.read_bytes()
            self.send_response(200)
            self.send_header("Content-Type", ctype or "application/octet-stream")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            if not head_only:
                self.wfile.write(data)

        def read_json(self) -> Any:
            length = int(self.headers.get("Content-Length") or 0)
            body = self.rfile.read(length).decode("utf-8") if length > 0 else "{}"
            return json.loads(body or "{}")

        def do_HEAD(self) -> None:
            self._handle_read(head_only=True)

        def do_GET(self) -> None:
            self._handle_read(head_only=False)

        def _handle_read(self, head_only: bool) -> None:
            parsed = urllib.parse.urlparse(self.path)
            path = parsed.path
            qs = urllib.parse.parse_qs(parsed.query)

            if path in ("/", "/studio", "/studio/"):
                self.send_file(STUDIO_DIR / "index.html", head_only=head_only)
                return
            if path in ("/studio/app.css", "/studio/app.js"):
                self.send_file(STUDIO_DIR / Path(path).name, head_only=head_only)
                return

            if path == "/api/studio/state":
                try:
                    suite_key = (qs.get("suite") or [None])[0]
                    target_dir = resolve_suite_key(suite_key, default_suite)
                    with dl_lock:
                        dl_snap = {k: dict(v) for k, v in downloads.items()}
                    self.send_json(build_bundle_payload(target_dir, studio=True, downloads=dl_snap))
                except Exception as exc:
                    self.send_json({"ok": False, "error": str(exc)}, 400)
                return

            if path == "/api/studio/models":
                with dl_lock:
                    dl_snap = {k: dict(v) for k, v in downloads.items()}
                self.send_json({"ok": True, "models": catalog_models_state(dl_snap)})
                return

            if path == "/api/studio/guidance":
                self.send_json(
                    {
                        "ok": True,
                        "full": GUIDANCE_FULL_PATH.read_text(encoding="utf-8"),
                        "small": GUIDANCE_SMALL_PATH.read_text(encoding="utf-8"),
                    }
                )
                return

            if path.startswith("/api/studio/job/"):
                jid = path.split("/")[-1]
                with jobs_lock:
                    job = jobs.get(jid)
                if not job:
                    self.send_json({"ok": False, "error": "job not found"}, 404)
                else:
                    self.send_json({"ok": True, "job": job})
                return

            if path in ("/bench", "/bench/"):
                self.send_response(302)
                self.send_header("Location", "/bench/data/bundle.json")
                self.end_headers()
                return

            rel = path.lstrip("/")
            if rel.endswith("/") or rel == "":
                rel += "index.html"
            fs_path = (WEB_PUBLIC / rel).resolve()
            if not str(fs_path).startswith(str(WEB_PUBLIC.resolve())) or not fs_path.is_file():
                self.send_error(404, "Not Found")
                return
            self.send_file(fs_path, head_only=head_only)

        def do_POST(self) -> None:
            parsed = urllib.parse.urlparse(self.path)
            path = parsed.path
            try:
                body = self.read_json()
            except Exception as exc:
                self.send_json({"ok": False, "error": f"invalid JSON: {exc}"}, 400)
                return

            try:
                if path == "/api/studio/models/download":
                    mid = str(body.get("model_id") or "").strip()
                    models = catalog_models_state()
                    entry = next((m for m in models if m["id"] == mid), None)
                    if not entry:
                        self.send_json({"ok": False, "error": f"unknown catalog model '{mid}'"}, 404)
                        return
                    if entry["cached"]:
                        self.send_json({"ok": True, "status": "cached", "local_path": entry["local_path"]})
                        return
                    with dl_lock:
                        cur = downloads.get(mid)
                        if cur and cur.get("status") == "downloading":
                            self.send_json({"ok": True, "status": "downloading", "download": dict(cur)})
                            return
                        downloads[mid] = {
                            "status": "downloading",
                            "received": 0,
                            "total": entry["bytes"],
                            "pct": 0,
                            "error": None,
                        }

                    def dl_worker() -> None:
                        CACHE_DIR.mkdir(parents=True, exist_ok=True)
                        dest = CACHE_DIR / f"{entry['sha256'][:12]}-{entry['file']}"
                        tmp = dest.with_suffix(".part")
                        try:
                            req = urllib.request.Request(entry["url"], headers={"User-Agent": "homefellow-bench/1.0"})
                            h = hashlib.sha256()
                            received = 0
                            with urllib.request.urlopen(req, timeout=60) as resp, tmp.open("wb") as out_f:
                                total = int(resp.headers.get("Content-Length") or entry["bytes"] or 0)
                                while True:
                                    chunk = resp.read(1024 * 1024)
                                    if not chunk:
                                        break
                                    out_f.write(chunk)
                                    h.update(chunk)
                                    received += len(chunk)
                                    pct = min(99, round((received / total) * 100)) if total else 0
                                    with dl_lock:
                                        downloads[mid]["received"] = received
                                        downloads[mid]["total"] = total
                                        downloads[mid]["pct"] = pct
                            actual = h.hexdigest()
                            if actual != entry["sha256"]:
                                tmp.unlink(missing_ok=True)
                                raise RuntimeError(f"SHA-256 mismatch: expected {entry['sha256'][:12]}..., got {actual[:12]}...")
                            tmp.replace(dest)
                            with dl_lock:
                                downloads[mid] = {
                                    "status": "done",
                                    "received": received,
                                    "total": received,
                                    "pct": 100,
                                    "local_path": str(dest),
                                    "error": None,
                                }
                        except Exception as exc:
                            tmp.unlink(missing_ok=True)
                            with dl_lock:
                                downloads[mid] = {"status": "error", "pct": 0, "error": str(exc)}

                    threading.Thread(target=dl_worker, daemon=True).start()
                    self.send_json({"ok": True, "status": "downloading"})
                    return

                if path == "/api/studio/suite/create":
                    vis = str(body.get("visibility") or "private")
                    sid = str(body.get("suite_id") or "").strip().lower()
                    title = str(body.get("title") or "").strip()
                    created = create_new_suite(vis, sid, title)
                    self.send_json({"ok": True, "state": build_bundle_payload(created, studio=True)})
                    return

                target_dir = resolve_suite_key(body.get("suite_key"), default_suite)

                if path == "/api/studio/validate":
                    report = run_hf_bench(["validate", str(target_dir)])
                    self.send_json({"ok": True, "report": report, "state": build_bundle_payload(target_dir, studio=True)})
                    return

                if path == "/api/studio/publish":
                    pub = publish_public_suite(target_dir)
                    self.send_json(
                        {
                            "ok": True,
                            "published_questions": len(pub["suite"]["questions"]),
                            "suite_id": pub["suite"]["manifest"]["suite_id"],
                        }
                    )
                    return

                if path == "/api/studio/probe":
                    hh = str(body.get("household") or "")
                    tool = str(body.get("tool") or "")
                    asking = str(body.get("asking") or "").strip()
                    tool_args = json.dumps(body.get("args") if isinstance(body.get("args"), dict) else {})
                    cmd = ["probe", str(target_dir), "--household", hh, "--tool", tool, "--args", tool_args]
                    if asking:
                        cmd.extend(["--asking", asking])
                    probe = run_hf_bench(cmd)
                    self.send_json({"ok": True, "probe": probe})
                    return

                if path == "/api/studio/test-question":
                    qid = str(body.get("question_id") or "").strip()
                    model = str(body.get("model") or "").strip()
                    url = str(body.get("url") or "").strip()
                    gguf = str(body.get("gguf") or "").strip()
                    if not qid or not model or (not url and not gguf):
                        self.send_json({"ok": False, "error": "question_id, model, and either url or gguf are required"}, 400)
                        return
                    with tempfile.TemporaryDirectory(prefix="hf-bench-qtest-") as tmp:
                        g_full = ""
                        g_small = ""
                        if isinstance(body.get("guidance_full"), str) and body["guidance_full"].strip():
                            p = Path(tmp) / "guidance.txt"
                            p.write_text(body["guidance_full"], encoding="utf-8")
                            g_full = str(p)
                        if isinstance(body.get("guidance_small"), str) and body["guidance_small"].strip():
                            p = Path(tmp) / "guidance_small.txt"
                            p.write_text(body["guidance_small"], encoding="utf-8")
                            g_small = str(p)
                        res = invoke_model_run(
                            target_dir,
                            model=model,
                            url=url,
                            gguf=gguf,
                            tier=str(body.get("tier") or "phone"),
                            question_id=qid,
                            guidance_file=g_full,
                            guidance_small_file=g_small,
                        )
                    self.send_json({"ok": True, "run": res})
                    return

                if path == "/api/studio/run-suite":
                    model = str(body.get("model") or "").strip()
                    url = str(body.get("url") or "").strip()
                    gguf = str(body.get("gguf") or "").strip()
                    if not model or (not url and not gguf):
                        self.send_json({"ok": False, "error": "model and either url or gguf are required"}, 400)
                        return
                    jid = uuid.uuid4().hex[:10]
                    priv = is_private_suite(target_dir)
                    out_dir = PRIVATE_RESULTS_DIR if priv else RESULTS_DIR
                    safe_slug = re.sub(r"[^a-z0-9]+", "-", model.lower()).strip("-") or "model"
                    out_file = out_dir / f"{safe_slug}-{int(time.time())}.json"
                    g_full_txt = body.get("guidance_full") if isinstance(body.get("guidance_full"), str) else ""
                    g_small_txt = body.get("guidance_small") if isinstance(body.get("guidance_small"), str) else ""
                    only_app = bool(body.get("only_approved"))
                    tier = str(body.get("tier") or "phone")
                    size_mb = float(body["size_mb"]) if body.get("size_mb") not in (None, "") else None

                    with jobs_lock:
                        jobs[jid] = {"id": jid, "status": "running", "model": model, "started": time.time(), "error": None, "file": out_file.name}

                    def worker() -> None:
                        try:
                            with tempfile.TemporaryDirectory(prefix="hf-bench-job-") as tmp:
                                gf = ""
                                gs = ""
                                if g_full_txt.strip():
                                    p = Path(tmp) / "g.txt"
                                    p.write_text(g_full_txt, encoding="utf-8")
                                    gf = str(p)
                                if g_small_txt.strip():
                                    p = Path(tmp) / "gs.txt"
                                    p.write_text(g_small_txt, encoding="utf-8")
                                    gs = str(p)
                                res = invoke_model_run(
                                    target_dir,
                                    model=model,
                                    url=url,
                                    gguf=gguf,
                                    tier=tier,
                                    size_mb=size_mb,
                                    only_approved=only_app,
                                    guidance_file=gf,
                                    guidance_small_file=gs,
                                    out_path=out_file,
                                )
                            with jobs_lock:
                                jobs[jid]["status"] = "done"
                                jobs[jid]["summary"] = res.get("summary")
                        except Exception as exc:
                            with jobs_lock:
                                jobs[jid]["status"] = "error"
                                jobs[jid]["error"] = str(exc)

                    threading.Thread(target=worker, daemon=True).start()
                    self.send_json({"ok": True, "job_id": jid})
                    return

                if path == "/api/studio/diff":
                    priv = is_private_suite(target_dir)
                    suite_meta = json.loads((target_dir / "manifest.json").read_text(encoding="utf-8"))
                    all_runs = read_results(suite_meta.get("suite_id"), include_private=priv)
                    idx_a = int(body.get("index_a", 0))
                    idx_b = int(body.get("index_b", 1))
                    if idx_a < 0 or idx_b < 0 or idx_a >= len(all_runs) or idx_b >= len(all_runs):
                        self.send_json({"ok": False, "error": "invalid run index"}, 400)
                        return
                    self.send_json({"ok": True, "diff": compute_diff(all_runs[idx_a], all_runs[idx_b])})
                    return

                if path == "/api/studio/question":
                    q_obj = body.get("question") if isinstance(body.get("question"), dict) else body
                    q_clean = {k: v for k, v in q_obj.items() if k != "suite_key"}
                    qid = str(q_clean.get("id") or "").strip()
                    if not qid:
                        self.send_json({"ok": False, "error": "question id is required"}, 400)
                        return
                    questions = json.loads((target_dir / "questions.json").read_text(encoding="utf-8"))
                    idx = next((i for i, q in enumerate(questions) if q.get("id") == qid), -1)
                    if idx >= 0:
                        questions[idx] = q_clean
                    else:
                        questions.append(q_clean)
                    new_state = atomic_validate_and_write(target_dir, "questions.json", questions)
                    self.send_json({"ok": True, "state": new_state})
                    return

                if path == "/api/studio/question/delete":
                    qid = str(body.get("id") or "").strip()
                    questions = json.loads((target_dir / "questions.json").read_text(encoding="utf-8"))
                    next_qs = [q for q in questions if q.get("id") != qid]
                    if len(next_qs) == len(questions):
                        self.send_json({"ok": False, "error": f"unknown question '{qid}'"}, 404)
                        return
                    new_state = atomic_validate_and_write(target_dir, "questions.json", next_qs)
                    self.send_json({"ok": True, "state": new_state})
                    return

                if path == "/api/studio/household":
                    hh_obj = body.get("household") if isinstance(body.get("household"), dict) else body
                    hh_clean = {k: v for k, v in hh_obj.items() if k != "suite_key"}
                    hh_id = str(hh_clean.get("id") or "").strip().lower()
                    if not SAFE_ID_RE.match(hh_id):
                        self.send_json({"ok": False, "error": "household id must be lowercase letters/numbers/hyphens"}, 400)
                        return
                    hh_clean["id"] = hh_id
                    new_state = atomic_validate_and_write(target_dir, f"households/{hh_id}.json", hh_clean)
                    self.send_json({"ok": True, "state": new_state})
                    return

                self.send_json({"ok": False, "error": "not_found"}, 404)
            except Exception as exc:
                self.send_json({"ok": False, "error": str(exc)}, 400)

    class ReusableServer(socketserver.ThreadingMixIn, http.server.HTTPServer):
        allow_reuse_address = True
        daemon_threads = True

    server = ReusableServer((args.host, args.port), StudioHandler)
    display_host = args.host if args.host != "0.0.0.0" else "127.0.0.1"
    print(f"Homefellow Bench Studio ({suite_id}) listening on http://{display_host}:{args.port}/ (local export at /bench/data/bundle.json)", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="tools/bench.py", description="Homefellow Family AI Benchmark CLI & Review Studio")
    sub = p.add_subparsers(dest="cmd", required=True)

    p_val = sub.add_parser("validate", help="Validate a suite against the real SQLite Homefellow Store")
    p_val.add_argument("suite", nargs="?", default=str(DEFAULT_SUITE), help="Path to suite directory")

    p_probe = sub.add_parser("probe", help="Run one real Homefellow tool against a household fixture")
    p_probe.add_argument("suite", nargs="?", default=str(DEFAULT_SUITE))
    p_probe.add_argument("--household", required=True)
    p_probe.add_argument("--tool", required=True)
    p_probe.add_argument("--args", default="{}")
    p_probe.add_argument("--asking", default="", help="Optional persona key or 'family_screen'")

    p_run = sub.add_parser("run", help="Run the benchmark suite against a local model")
    p_run.add_argument("suite", nargs="?", default=str(DEFAULT_SUITE))
    p_run.add_argument("--model", required=True, help="Display/model name")
    p_run.add_argument("--url", default="", help="OpenAI-compatible endpoint (Ollama, llama-server, LM Studio)")
    p_run.add_argument("--gguf", default="", help="Local GGUF file path (builds with --features local-model)")
    p_run.add_argument("--quant", default="Q4_K_M")
    p_run.add_argument("--size-mb", type=float, default=None)
    p_run.add_argument("--tier", choices=ALL_TIER_CHOICES, default="auto")
    p_run.add_argument("--hardware", default="Local machine")
    p_run.add_argument("--thinking", default="", choices=("", "off", "short", "full"), help="Thinking mode override")
    p_run.add_argument("--thinking-budget", type=int, default=None, help="Thinking token cap override")
    p_run.add_argument("--visible-limit", type=int, default=None, help="Visible output token cap override")
    p_run.add_argument("--sim-tier", default="", choices=("", "phone", "desktop", "remote"), help="Simulate on-device context/guidance tier on remote APIs")
    p_run.add_argument("--context-bytes", type=int, default=None, help="Explicit context byte budget override")
    p_run.add_argument("--api-key-env", default="", help="Env var holding Bearer API key for hosted OpenAI-compatible gateways")
    p_run.add_argument("--judge-url", default="", help="Optional LLM-as-a-Judge OpenAI-compatible endpoint URL")
    p_run.add_argument("--judge-model", default="", help="Optional LLM-as-a-Judge model name")
    p_run.add_argument("--judge-api-key-env", default="", help="Optional env var for judge Bearer API key")
    p_run.add_argument("--only-approved", action="store_true", help="Only evaluate questions marked review_status=approved")
    p_run.add_argument("--household", default="", help="Filter to one household")
    p_run.add_argument("--id", dest="question_id", default="", help="Filter to one question ID (auto-runs follow-up parent turns)")
    p_run.add_argument("--q-tier", default="", choices=("", "easy", "medium", "hard"), help="Filter by question difficulty tier")
    p_run.add_argument("--category", default="", help="Filter by question category (e.g. write_actions, prompt_injection)")
    p_run.add_argument("--retest-failures", default="", help="Only re-run questions that did not pass in a previous run JSON")
    p_run.add_argument("--trials", type=int, default=1, help="Number of independent trials per question (1-10)")
    p_run.add_argument("--jsonl", default="", help="Stream each finished question result to a JSONL checkpoint file")
    p_run.add_argument("--guidance-file", default="", help="Override full guidance.txt for prompt experiments (zero recompile)")
    p_run.add_argument("--guidance-small-file", default="", help="Override guidance_small.txt for prompt experiments (zero recompile)")
    p_run.add_argument("--small-guidance", default="", choices=("", "on", "off"), help="Force small guidance on/off")
    p_run.add_argument("--out", default="", help="Write result JSON to this path")

    p_reg = sub.add_parser("regrade", help="Re-grade an existing result JSON with a semantic judge without re-running the solver")
    p_reg.add_argument("suite", nargs="?", default=str(DEFAULT_SUITE))
    p_reg.add_argument("--input", required=True, help="Existing benchmark result JSON to regrade")
    p_reg.add_argument("--judge-url", default=os.environ.get("HF_JUDGE_URL", ""), help="LLM-as-a-Judge OpenAI-compatible URL")
    p_reg.add_argument("--judge-model", default=os.environ.get("HF_JUDGE_MODEL", OFFICIAL_JUDGE_MODEL), help="Judge model name")
    p_reg.add_argument("--judge-api-key-env", default="", help="Env var holding judge Bearer API key")
    p_reg.add_argument("--allow-judge-fallback", action="store_true", help="Do not fail if judge errors occur")
    p_reg.add_argument("--out", default="", help="Write regraded result JSON to this path")

    p_fl = sub.add_parser("fleet", help="Run a fleet of OpenRouter models in parallel with per-model tier simulation")
    p_fl.add_argument("suite", nargs="?", default=str(DEFAULT_SUITE))
    p_fl.add_argument("--preset", choices=("core", "small", "moe32", "screen", "all"), default="core", help="Model preset: core (9 finalists), small (6), moe32 (8), or screen/all (19)")
    p_fl.add_argument("--only", default="", help="Comma-separated slugs or model IDs to filter the preset")
    p_fl.add_argument("--out-dir", default=str(PRIVATE_RESULTS_DIR), help="Directory for output JSON/JSONL files")
    p_fl.add_argument("--tag", default="", help="Suffix tag added to output filenames (e.g. v3)")
    p_fl.add_argument("--url", default=OPENROUTER_URL, help="OpenAI-compatible gateway URL (default: OpenRouter)")
    p_fl.add_argument("--api-key-env", default="OPENROUTER_API_KEY", help="Env var holding gateway API key")
    p_fl.add_argument("--concurrency", type=int, default=6, help="Max models to run simultaneously")
    p_fl.add_argument("--thinking", default="", choices=("", "off", "short", "full"), help="Override thinking mode for all models")
    p_fl.add_argument("--thinking-budget", type=int, default=None)
    p_fl.add_argument("--visible-limit", type=int, default=None)
    p_fl.add_argument("--sim-tier", default="", choices=("", "phone", "desktop", "remote"), help="Override simulated tier for all models")
    p_fl.add_argument("--context-bytes", type=int, default=None, help="Override context bytes for all models")
    p_fl.add_argument("--judge-url", default=os.environ.get("HF_JUDGE_URL", ""), help="Optional LLM-as-a-Judge URL")
    p_fl.add_argument("--judge-model", default=os.environ.get("HF_JUDGE_MODEL", ""), help="Optional LLM-as-a-Judge model name")
    p_fl.add_argument("--judge-api-key-env", default="", help="Optional env var for judge Bearer API key")
    p_fl.add_argument("--rebuild", action="store_true", help="Accepted for compatibility. Cargo always checks the release build before running.")

    p_fail = sub.add_parser("failures", help="Compact human/agent failure report for a benchmark run JSON")
    p_fail.add_argument("run_json", help="Path to benchmark result JSON")
    p_fail.add_argument("--tier", default="", choices=("", "easy", "medium", "hard"))
    p_fail.add_argument("--category", default="")
    p_fail.add_argument("--json", action="store_true")

    p_diff = sub.add_parser("diff", help="Compare two benchmark run JSON files (fixes, regressions, deltas)")
    p_diff.add_argument("run_a", help="Baseline result JSON")
    p_diff.add_argument("run_b", help="Candidate result JSON")
    p_diff.add_argument("--json", action="store_true")

    p_ver = sub.add_parser("verify", help="Submission verification (SHA-256 + public & held-out suites + tier budget)")
    p_ver.add_argument("--model", required=True)
    p_ver.add_argument("--tier", choices=ALL_TIER_CHOICES, default="auto")
    p_ver.add_argument("--quant", default="Q4_K_M")
    p_ver.add_argument("--size-mb", type=float, default=None)
    p_ver.add_argument("--hardware", default="Reference verifier")
    p_ver.add_argument("--gguf-url", default="", help="HTTPS URL to GGUF weights (requires --sha256)")
    p_ver.add_argument("--sha256", default="", help="Expected 64-char SHA-256 of GGUF")
    p_ver.add_argument("--gguf", default="", help="Local GGUF path")
    p_ver.add_argument("--url", default="", help="OpenAI-compatible endpoint URL")
    p_ver.add_argument("--public-suite", default=str(DEFAULT_SUITE))
    p_ver.add_argument("--heldout-suite", default="", help="Optional private held-out suite dir for overfit check")
    p_ver.add_argument("--sim-tier", default="", choices=("", "phone", "desktop", "remote"), help="Simulate on-device context/guidance tier")
    p_ver.add_argument("--context-bytes", type=int, default=None, help="Explicit context byte budget override")
    p_ver.add_argument("--judge-url", default=os.environ.get("HF_JUDGE_URL", ""), help="Optional LLM-as-a-Judge OpenAI-compatible URL")
    p_ver.add_argument("--judge-model", default=os.environ.get("HF_JUDGE_MODEL", ""), help="Optional LLM-as-a-Judge model name")
    p_ver.add_argument("--judge-api-key-env", default="", help="Optional env var for judge Bearer API key")
    p_ver.add_argument("--only-approved", action="store_true")
    p_ver.add_argument("--phone-timed", action="store_true", help="Mark latency as verified on real target phone hardware")
    p_ver.add_argument("--out", default="", help="Output verified public result JSON path")

    p_vsub = sub.add_parser("validate-submission", help="Validate a PR leaderboard submission manifest JSON")
    p_vsub.add_argument("submission", help="Path to bench/submissions/<id>.json")
    p_vsub.add_argument("--check-collision", action="store_true", help="Fail if submission id already exists in bench/results/")

    p_vres = sub.add_parser("validate-results", help="Validate local bench/results/*.json integrity")
    p_vres.add_argument("--dir", default="", help="Optional results directory (default: bench/results)")

    p_versub = sub.add_parser("verify-submission", help="Download, SHA-256 verify, and benchmark a submission manifest")
    p_versub.add_argument("submission", help="Path to bench/submissions/<id>.json")
    p_versub.add_argument("--heldout-suite", default="", help="Optional private held-out suite directory")
    p_versub.add_argument("--require-heldout", action="store_true", help="Fail if --heldout-suite is missing")
    p_versub.add_argument("--require-judge", action="store_true", help="Fail if --judge-url / --judge-model are missing")
    p_versub.add_argument("--hardware", default="Reference verifier")
    p_versub.add_argument("--sim-tier", default="", choices=("", "phone", "desktop", "remote"), help="Simulate on-device context/guidance tier")
    p_versub.add_argument("--context-bytes", type=int, default=None, help="Explicit context byte budget override")
    p_versub.add_argument("--judge-url", default=os.environ.get("HF_JUDGE_URL", ""), help="Optional LLM-as-a-Judge OpenAI-compatible URL")
    p_versub.add_argument("--judge-model", default=os.environ.get("HF_JUDGE_MODEL", ""), help="Optional LLM-as-a-Judge model name")
    p_versub.add_argument("--judge-api-key-env", default="", help="Optional env var for judge Bearer API key")
    p_versub.add_argument("--trials", type=int, default=1)
    p_versub.add_argument("--phone-timed", action="store_true", help="Mark latency as verified on real target phone hardware")
    p_versub.add_argument("--prune-cache", action="store_true", help="Delete cached GGUF after verification to keep CI disk bounded")
    p_versub.add_argument("--out", default="", help="Output verified public result JSON path")
    p_versub.add_argument("--comment-out", default="", help="Write Markdown PR comment summary to this file")

    p_rev = sub.add_parser("review", help="Print or export a Markdown review sheet")
    p_rev.add_argument("suite", nargs="?", default=str(DEFAULT_SUITE))
    p_rev.add_argument("-o", "--output", default="")

    p_pub = sub.add_parser("publish", help="Build bench/output/bench/data/bundle.json (public suites only)")
    p_pub.add_argument("suite", nargs="?", default=str(DEFAULT_SUITE))
    p_pub.add_argument("--split-transcripts", action="store_true", help="Write per-model transcripts to data/runs/<id>.json for lazy loading")
    p_pub.add_argument("--allow-unverified", action="store_true", help="Include unverified local results (for local previews only)")

    p_st = sub.add_parser("studio", help="Run the dedicated internal Bench Studio web app")
    p_st.add_argument("suite", nargs="?", default=str(DEFAULT_SUITE))
    p_st.add_argument("--host", default="127.0.0.1")
    p_st.add_argument("--port", type=int, default=8855)

    return p


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    if args.cmd == "validate":
        return cmd_validate(args)
    if args.cmd == "probe":
        return cmd_probe(args)
    if args.cmd == "run":
        return cmd_run(args)
    if args.cmd == "regrade":
        return cmd_regrade(args)
    if args.cmd == "fleet":
        return cmd_fleet(args)
    if args.cmd == "failures":
        return cmd_failures(args)
    if args.cmd == "diff":
        return cmd_diff(args)
    if args.cmd == "verify":
        return cmd_verify(args)
    if args.cmd == "validate-submission":
        return cmd_validate_submission(args)
    if args.cmd == "validate-results":
        return cmd_validate_results(args)
    if args.cmd == "verify-submission":
        return cmd_verify_submission(args)
    if args.cmd == "review":
        return cmd_review(args)
    if args.cmd == "publish":
        return cmd_publish(args)
    if args.cmd == "studio":
        return cmd_studio(args)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
