"""Summarize private Actions snapshots and optional client receipts. Never a release gate."""
import argparse
from collections import Counter, defaultdict
from datetime import datetime
import json
from pathlib import Path
import re
from statistics import median

# Default labels name the machine, not the pool that pays for it.
GENERIC_LABELS = {"self-hosted", "linux", "macos", "windows", "x64", "arm64", "arm"}


def seconds(start, end):
    if not start or not end:
        return None
    elapsed = (datetime.fromisoformat(end.replace("Z", "+00:00")) -
               datetime.fromisoformat(start.replace("Z", "+00:00"))).total_seconds()
    # GitHub's timestamps are rounded independently. Never turn clock skew into work.
    return int(elapsed) if elapsed >= 0 else None


def receipts(folder, key):
    """Report only supplied outcomes. An absent upload says nothing about individual cases."""
    rows = defaultdict(list)
    shards = defaultdict(set)
    for path in sorted(folder.rglob("*.json")):
        data = json.loads(path.read_text())
        run = data["run"]
        if f"{run['id']}-{run['attempt']}" != key:
            raise ValueError(f"Wrong attempt in {path}")
        if data.get("suite") == "plan":
            continue  # Enumeration is not an execution.
        group = data.get("profile") or "browser-" + data["suite"]
        shard = data.get("shard")
        seen = shards[group]
        if shard in seen or (seen and (shard is None or None in seen)):
            raise ValueError(f"Duplicate {group} for {key}")
        seen.add(shard)
        rows[group].extend((name, result.lower()) for name, result in data["tests"])
    groups = {}
    for group, tests in rows.items():
        counts = Counter(name for name, _ in tests)
        groups[group] = dict(
            outcomes=Counter(result for _, result in tests),
            skipped=[name for name, result in tests if result == "skipped"],
            failed=[name for name, result in tests if result not in ("passed", "skipped")],
            duplicates=[name for name, count in counts.items() if count > 1],
        )
    return groups


def failed_cases(path):
    """Recognizable diagnostics from a raw Actions job log, even if upload never ran."""
    # Device identity is often ambiguous in interleaved logs. Group by platform.
    with path.open(errors="replace") as log:
        for line in log:
            stamp, _, text = line.strip().partition(" ")
            if not re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z", stamp):
                continue
            text = text.strip()
            android = re.fullmatch(r"\d+\) (\w+)\(org\.homefellow\.app\.([\w.]+)\)", text)
            apple = re.match(r"Test Case '-\[([\w.]+) (\w+)\]' failed \(", text)
            browser = re.fullmatch(r"\d+\) \[(chromium|webkit)\] › (tests/.*?spec\.ts):\d+:\d+ › (.+)", text)
            if android:
                yield stamp, f"android / {android[2]}/{android[1]}"
            elif apple:
                yield stamp, f"apple / {apple[1]}/{apple[2]}"
            elif browser:
                yield stamp, f"{browser[1]} / {browser[2]} / {browser[3]}"


def runner(job):
    """Runner pool from requested labels. Runner names and IDs stay out of the report."""
    labels = job.get("labels") or []
    if "self-hosted" in labels:
        custom = [label for label in labels if label.lower() not in GENERIC_LABELS]
        return "self-hosted " + "+".join(custom or labels)
    return "hosted " + labels[0] if labels else "unknown"


def cost():
    return dict(jobs=0, queue_s=0, max_queue_s=0, execution_s=0, failed=0)


def charge(total, job):
    total["jobs"] += job.get("jobs", 1)
    total["queue_s"] += job["queue_s"] or 0
    total["max_queue_s"] = max(total["max_queue_s"], job.get("max_queue_s", job["queue_s"]) or 0)
    total["execution_s"] += job.get("execution_s", job.get("duration_s")) or 0
    total["failed"] += job["failed"] if "failed" in job else job["result"] == "failure"


def timing(job, origin):
    result = job["conclusion"]
    if result == "skipped" or (result == "cancelled" and not job["steps"]):
        return dict(result=result)
    steps = [
        dict(name=s["name"], result=s["conclusion"],
             duration_s=seconds(s.get("started_at"), s.get("completed_at")),
             end_s=seconds(origin, s.get("completed_at")))
        for s in job["steps"]
    ]
    return dict(result=result, runner=runner(job), created_s=seconds(origin, job["created_at"]),
                queue_s=seconds(job["created_at"], job["started_at"]),
                duration_s=seconds(job["started_at"], job["completed_at"]),
                end_s=seconds(origin, job["completed_at"]), steps=steps)


def attempt(folder, run, number, failures):
    key = f"{run['id']}-{number}"
    row = dict(id=key, event=run["event"], head=run["head_sha"], attempts=run["run_attempt"])
    if number == run["run_attempt"]:
        row["workflow_result"] = run.get("conclusion")
    path = folder / f"jobs-{key}.json"
    if not path.exists():
        return dict(row, error="missing job snapshot")
    snapshot = json.loads(path.read_text())
    jobs = snapshot["jobs"]
    if not jobs and snapshot["total_count"] == 0:
        return dict(row, error="no jobs recorded")
    if (len(jobs) != snapshot["total_count"]
            or len({j["id"] for j in jobs}) != len(jobs)
            or len({j["name"] for j in jobs}) != len(jobs)
            or any((j["run_id"], j["run_attempt"], j["head_sha"]) !=
                   (run["id"], number, run["head_sha"]) for j in jobs)):
        raise ValueError(f"Partial, duplicate or mixed jobs in {path}")

    # run_started_at belongs to the latest attempt only. Never charge earlier
    # work or time awaiting a human rerun to the retry.
    origin = run["created_at"] if number == 1 else None
    if number > 1 and number == run["run_attempt"]:
        origin = run.get("run_started_at")
    first = min(j["created_at"] for j in jobs)
    row["last_completed"] = max((j["completed_at"] for j in jobs if j.get("completed_at")), default=None)
    row["start"] = origin or first
    row["from_first_job"] = not origin
    rows = {j["name"]: timing(j, row["start"]) for j in jobs}
    row["jobs"] = rows
    prefix = "clients / " if "clients / CI Status" in rows else ""
    gate = prefix + "CI Status"
    row["fast_gate_s"] = next((j.get("end_s") for name, j in rows.items()
                               if name.startswith(prefix + "Fast Gate")), None)
    row["status"] = rows.get(gate, {}).get("result")
    row["elapsed_s"] = rows.get(gate, {}).get("end_s")
    # Use timestamps of actual upstream jobs. They overlap, and their queues
    # can also include unrelated work. Ties are common at second resolution.
    ends = {name: j["end_s"] for name, j in rows.items()
            if name != gate and name.startswith(prefix) and j.get("end_s") is not None}
    last = max(ends.values(), default=None)
    row["last_dependency"] = [name for name, end in ends.items() if end == last and gate in rows]

    # A job's check turns red when the job completes. CI Status reports later,
    # once every dependency has finished.
    red = min(((j["end_s"], name) for name, j in rows.items()
               if name != gate and name.startswith(prefix)
               and j["result"] == "failure" and j.get("end_s") is not None), default=None)
    row["first_failed_job"] = dict(job=red[1], at_s=red[0]) if red else None
    row["failure_lead_s"] = (row["elapsed_s"] - red[0]
                             if red and row["elapsed_s"] is not None else None)

    # Queue is waiting for a runner. Execution is runner occupancy.
    platforms = defaultdict(cost)
    # A job created before this attempt began belongs to an earlier attempt.
    for job in rows.values():
        if "runner" in job and job["created_s"] is not None:
            charge(platforms[job["runner"]], job)
    row["platforms"] = dict(sorted(platforms.items()))
    row["wait_s"] = sum(p["queue_s"] for p in platforms.values())
    row["execution_s"] = sum(p["execution_s"] for p in platforms.values())

    gaps = []
    if row["from_first_job"]:
        gaps.append("start is first job creation")
    if gate not in rows:
        gaps.append("no CI Status job")
    for source in jobs:
        name, job = source["name"], rows[source["name"]]
        if job["result"] is None:
            gaps.append(f"{name}: not completed")
        elif "runner" in job:
            if job["runner"] == "unknown":
                gaps.append(f"{name}: no runner labels")
            if job["created_s"] is None:
                gaps.append(f"{name}: created before attempt start")
            if job["queue_s"] is None or job["duration_s"] is None:
                gaps.append(f"{name}: unusable timestamps")
        if job["result"] == "failure":
            if not (folder / f"failure-{source['id']}.log").is_file():
                gaps.append(f"{name}: no raw log")
            if not any(s["result"] == "failure" for s in job["steps"]):
                gaps.append(f"{name}: no failed step")
    row["incomplete"] = gaps

    signals = []
    for source in jobs:
        name = source["name"]
        job = rows[name]
        if job["result"] != "failure":
            continue
        log = folder / f"failure-{source['id']}.log"
        if log.is_file():
            job["logged_failures"] = []
            for stamp, label in failed_cases(log):
                job["logged_failures"].append(dict(case=label, at_s=seconds(row["start"], stamp)))
                failures["logs"][label].add(key)
        failed = [s for s in job["steps"] if s["result"] == "failure"]
        for step in failed or [dict(name=None, end_s=job["end_s"])]:
            if name != gate:
                label = name + " / " + (step["name"] or "(no failed step)")
                failures["steps"][label].add(key)
            if step["end_s"] is not None:
                signals.append(dict(job=name, step=step["name"], at_s=step["end_s"]))
    row["first_failure"] = min(signals, key=lambda s: s["at_s"], default=None)
    row["receipts"] = receipts(folder / "receipts" / key, key)
    for group, outcomes in row["receipts"].items():
        for name in outcomes["failed"]:
            failures["cases"][group + " / " + name].add(key)
    return row


def report(folder):
    runs = json.loads((folder / "runs.json").read_text())
    if isinstance(runs, dict):
        runs = runs["workflow_runs"]
    if not runs or len({run["id"] for run in runs}) != len(runs) or any(run["run_attempt"] < 1 for run in runs):
        raise ValueError("Expected a nonempty sample of distinct runs")
    failures = {kind: defaultdict(set) for kind in ("steps", "cases", "logs")}
    attempts = [attempt(folder, run, number, failures)
                for run in runs for number in range(1, run["run_attempt"] + 1)]
    repeated = {kind: {name: sorted(keys) for name, keys in groups.items() if len(keys) > 1}
                for kind, groups in failures.items()}

    platforms = defaultdict(cost)
    for row in attempts:
        for name, total in row.get("platforms", {}).items():
            charge(platforms[name], total)
    leads = [row["failure_lead_s"] for row in attempts if row.get("failure_lead_s") is not None]
    red = [row for row in attempts if row.get("first_failed_job")]
    first_failures = dict(
        attempts=len(red),
        jobs=dict(Counter(row["first_failed_job"]["job"] for row in red).most_common()),
        lead_s=dict(median=median(leads), max=max(leads)) if leads else None,
        gate_not_failed=sorted(row["id"] for row in red if row["status"] != "failure"),
    )

    retries, index = [], 0
    for run in runs:
        rows = attempts[index:index + run["run_attempt"]]
        index += run["run_attempt"]
        if len(rows) < 2:
            continue
        waits = [seconds(before.get("last_completed"), after.get("start"))
                 for before, after in zip(rows, rows[1:])]
        recovered = [sorted(name for name, job in before.get("jobs", {}).items()
                            if job["result"] == "failure" and not name.endswith("CI Status")
                            and after.get("jobs", {}).get(name, {}).get("result") == "success")
                     for before, after in zip(rows, rows[1:])]
        retries.append(dict(run=str(run["id"]), status=[row.get("status") for row in rows],
                            execution_s=[row.get("execution_s") for row in rows],
                            rerun_wait_s=waits, recovered=recovered))

    incomplete = [dict(id=row["id"], reason=reason) for row in attempts
                  for reason in ([row["error"]] if "error" in row else row["incomplete"])]
    return dict(runs=len(runs), attempts=attempts, repeated_failures=repeated,
                platforms=dict(sorted(platforms.items())), first_failures=first_failures,
                retries=retries, incomplete=incomplete)


def summary(data):
    yield f"{data['runs']} workflows, {len(data['attempts'])} attempts. Times in seconds."
    yield "RUN-ATTEMPT  HEAD      EVENT         CI STATUS  FAST  ELAPSED  JOBS SKIPPED  RECEIPTS  LAST DEPENDENCY"
    for row in data["attempts"]:
        label = f"{row['id']}  {row['head'][:8]}  {row['event']:12}"
        if "error" in row:
            yield f"{label}  {row['error']}"
            continue
        skipped = sum(j["result"] == "skipped" for j in row["jobs"].values())
        fast = row["fast_gate_s"] if row["fast_gate_s"] is not None else "?"
        elapsed = row["elapsed_s"] if row["elapsed_s"] is not None else "?"
        yield (f"{label}  {row['status'] or '?':9}  {fast:>4}  {elapsed:>7}  {skipped:>12}  "
               f"{len(row['receipts']):>8}  {', '.join(row['last_dependency'])}")
        signal = row["first_failure"]
        if signal:
            yield f"  +{signal['at_s']}s  {signal['job']} / {signal['step'] or '(no failed step)'}"
    for kind, failures in data["repeated_failures"].items():
        for label, attempts in failures.items():
            yield f"Repeated ({kind})  {label}  {', '.join(attempts)}"
    # Sections below are appended so earlier lines keep their format.
    if "platforms" not in data:
        return
    first = data["first_failures"]
    lead = first["lead_s"]
    yield (f"First failed job in {first['attempts']} attempts"
           + (f". CI Status followed by median {lead['median']}s, max {lead['max']}s." if lead else "."))
    yield "RUN-ATTEMPT  FIRST RED  CI STATUS  LATER  JOB"
    for row in data["attempts"]:
        if row.get("first_failed_job"):
            red = row["first_failed_job"]
            gate = row["elapsed_s"] if row["elapsed_s"] is not None else "?"
            later = row["failure_lead_s"] if row["failure_lead_s"] is not None else "?"
            yield f"{row['id']}  {red['at_s']:>9}  {gate:>9}  {later:>5}  {red['job']}"
    for name, count in first["jobs"].items():
        yield f"First failed job  {count:>3}  {name}"
    if first["gate_not_failed"]:
        yield f"Red job, CI Status not failure  {', '.join(first['gate_not_failed'])}"
    yield "PLATFORM                          JOBS  QUEUE  MAX QUEUE  EXECUTION  FAILED"
    for name, p in data["platforms"].items():
        yield (f"{name:32}  {p['jobs']:>4}  {p['queue_s']:>5}  {p['max_queue_s']:>9}  "
               f"{p['execution_s']:>9}  {p['failed']:>6}")
    for retry in data["retries"]:
        recovered = "; ".join(", ".join(names) or "-" for names in retry["recovered"])
        yield (f"Retry {retry['run']}  status {' > '.join(s or '?' for s in retry['status'])}  "
               f"execution {' > '.join(str(s) if s is not None else '?' for s in retry['execution_s'])}s  "
               f"rerun wait {', '.join(str(s) if s is not None else '?' for s in retry['rerun_wait_s'])}s  "
               f"recovered {recovered}")
    reasons = Counter(item["reason"].rpartition(": ")[2] for item in data["incomplete"])
    if reasons:
        yield "Incomplete  " + ", ".join(f"{reason} x{count}" for reason, count in reasons.most_common())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="runs.json, jobs-ID-ATTEMPT.json and optional receipts/ID-ATTEMPT/")
    parser.add_argument("--json", action="store_true", help="include per-job, step and test details")
    args = parser.parse_args()
    data = report(args.directory)
    print(json.dumps(data, indent=2) if args.json else "\n".join(summary(data)))
