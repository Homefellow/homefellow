"""Audit independently listed Playwright cases against the complete set of CI shards."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2] / "apps/web"
ENGINES = ("chromium", "webkit")
SHARDS = tuple(str(i) for i in range(1, 7))
MINIMUM = 926  # Per engine, including the two explicitly reserved speed checks.
OPTIONAL = {
    "The optimized speed test runs the real household lookup and records its cache hits",
    "The optional speed test opens without downloading weights or reading a live household",
}


def suites(full):
    return ("plan", "smoke", *(SHARDS if full else ()))


def named():
    rows = set()
    for line in (ROOT / "tests/client-smoke.txt").read_text(encoding="utf-8").splitlines():
        file, *title = line.split(" › ")
        if not title or not file.endswith(".spec.ts"):
            raise ValueError("Malformed smoke case")
        for engine in ENGINES:
            key = " | ".join((engine, file.removesuffix(".spec.ts"), " / ".join(title)))
            if key in rows:
                raise ValueError(f"Duplicate smoke case {key}")
            rows.add(key)
    return rows


def inventory(plan):
    expected = set(plan)
    if len(expected) != len(plan):
        raise ValueError("Duplicate browser case")
    for key in expected:
        engine, file, title = key.split(" | ", 2)
        if engine not in ENGINES or not file or not title:
            raise ValueError(f"Unexpected browser case {key}")
        if not all(f"{name} | {file} | {title}" in expected for name in ENGINES):
            raise ValueError(f"Missing engine for {file} {title}")
    reserved = {f"{engine} | ask-speed | {title}" for title in OPTIONAL for engine in ENGINES}
    if len(expected) < len(ENGINES) * MINIMUM or not reserved <= expected:
        raise ValueError("Missing standard or reserved browser cases")
    return expected, reserved


def executed(suite, report, reserved):
    wanted = None if suite == "smoke" else {"current": int(suite), "total": len(SHARDS)}
    if report["shard"] != wanted or report["duration"] <= 0:
        raise ValueError(f"Wrong shard or duration for {suite}")
    seen = set()
    for key, result in report["tests"]:
        if key in seen or result != ("skipped" if key in reserved else "passed"):
            raise ValueError(f"Duplicate or incomplete browser result {key}")
        seen.add(key)
    if not (seen - reserved):
        raise ValueError(f"No completed cases for {suite}")
    return seen


def verify(reports, full):
    if set(reports) != set(suites(full)):
        raise ValueError("Missing or extra browser suites")
    build = reports["plan"]
    for field in ("source", "app", "wasm"):
        if not re.fullmatch("[0-9a-f]{64}", build[field]):
            raise ValueError(f"Invalid browser {field} digest")
    for name, report in reports.items():
        if (report["suite"] != name or not report["node"]
                or any(report[k] != build[k] for k in ("source", "app", "wasm", "node"))):
            raise ValueError(f"Wrong suite or stale browser build for {name}")
    expected, reserved = inventory(build["inventory"])
    smoke = executed("smoke", reports["smoke"], set())
    if smoke != named() or not smoke <= expected - reserved:
        raise ValueError("The smoke selection did not complete on both engines")
    if full:
        seen = set()
        for name in SHARDS:
            part = executed(name, reports[name], reserved)
            if seen & part:
                raise ValueError(f"Overlapping browser results in shard {name}")
            seen.update(part)
        if seen != expected:
            raise ValueError("Missing or unexpected cases in browser shards")
