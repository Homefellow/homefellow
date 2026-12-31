"""Read the trusted verifier's result for this exact PR or main merge and attempt."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
from urllib.parse import urlencode

if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import ci

REPOSITORY = "Homefellow/homefellow"
REPOSITORY_ID = 1511930208
# Numeric GitHub IDs. The independently installed controller checks its own
# copy of this list and never imports policy from a PR.
REPORTER = 41305919
TRUSTED = frozenset({REPORTER})
# Cover only these reviewed job groups. A new platform or new job
# must have a worker and corresponding validation before it can move.
WORKERS = {
    "android": ("android", "arm"),
    "browser": ("browser",),
    "ios": ("ios",),
    "macos": ("macos",),
    "rust": ("rust",),
}
HOSTS = {"apple": frozenset({"ios", "macos"}), "linux": frozenset({"rust", "android", "browser"})}
CANCELLED = "Private checks cancelled or superseded."
INCOMPLETE = "Private checks failed or returned incomplete evidence."
JOBS = frozenset({
    "android", "android-arm32", "android-gradle", "android-test-apks", "android-installed",
    "browser-build", "browser", "ios-build", "ios", "macos",
    "rust-core-and-matrix", "rust-histories", "rust-checks",
})


def worker_names(areas):
    return {worker for area in areas for worker in WORKERS[area]}


def eligible(event, env):
    try:
        if (env["GITHUB_REPOSITORY"] != REPOSITORY or env["GITHUB_RUN_ATTEMPT"] != "1"
                or env["GITHUB_ACTOR"] != env["GITHUB_TRIGGERING_ACTOR"]
                or event["sender"]["id"] not in TRUSTED
                or str(event["sender"]["id"]) != env["GITHUB_ACTOR_ID"]
                or event["repository"]["id"] != REPOSITORY_ID):
            return False
        if env["GITHUB_EVENT_NAME"] == "push":
            revision = env["GITHUB_SHA"]
            base = ci.push_base(event, env, revision)
            return bool(base and ci.reviewed_merge(base, revision))
        pr = event["pull_request"]
        return (env["GITHUB_EVENT_NAME"] == "pull_request"
                and pr["user"]["id"] in TRUSTED and pr["base"]["ref"] == "main"
                and pr["base"]["repo"]["id"] == pr["head"]["repo"]["id"] == REPOSITORY_ID
                and event["action"] in {"opened", "synchronize", "reopened"})
    except (KeyError, TypeError, OSError, subprocess.SubprocessError):
        return False


def trusted_merge(events, base, revision, actor):
    """Another ordinary merge can land while this exact integration is testing."""
    matches = [row for row in events if row.get("after") == revision]
    if len(matches) != 1:
        return False
    row = matches[0]
    return (row.get("ref") == "refs/heads/main" and row.get("activity_type") == "pr_merge"
            and row.get("before") == base and actor in TRUSTED
            and (row.get("actor") or {}).get("id") == actor)


def trusted_pushes(events, branch, head):
    """Require a contiguous GitHub activity history back to branch creation."""
    for event in events:
        if (event["ref"] != "refs/heads/" + branch or event["after"] != head
                or (event.get("actor") or {}).get("id") not in TRUSTED
                or event["activity_type"] not in ("push", "force_push", "branch_creation")):
            return False
        if event["activity_type"] == "branch_creation":
            return True
        head = event["before"]
    return False


def context(run_id, attempt, areas, event="pull_request"):
    prefix = {"pull_request": "private-pr/v3", "push": "private-main/v1"}[event]
    return f"{prefix}/{run_id}/{attempt}/" + ",".join(sorted(worker_names(areas)))


def status(rows, key, sha):
    # GitHub returns newest first. Ignore statuses from any other principal,
    # including Actions tokens, even if they use the same context name.
    for row in rows:
        if row["context"] == key and (row.get("creator") or {}).get("id") == REPORTER:
            if row["url"] != f"https://api.github.com/repos/{REPOSITORY}/statuses/{sha}":
                raise ValueError("Unexpected private result URL")
            if row["state"] == "pending":
                return "pending"
            report = row["description"] or ""
            # Only show known controller messages in public logs.
            if row["state"] == "failure" and report in (CANCELLED, INCOMPLETE):
                raise ValueError(f"{report} Re-run all jobs for a fresh hosted run.")
            if row["state"] == "success" and re.fullmatch(
                    r"Verified [0-9a-f]{64} [1-9][0-9]* workers? in [0-9]+s", report):
                if int(report.split()[2]) != len(key.split("/")[-1].split(",")):
                    raise ValueError("Wrong worker count")
                print(report)
                return report.split()[1]
            raise ValueError("Private verification failed or returned an invalid result")
    return None


def query(path):
    return json.loads(subprocess.check_output(["gh", "api", f"repos/{REPOSITORY}/{path}"], timeout=15))


def read(selected):
    """Only complete host groups can be claimed, with one immutable context per attempt."""
    run_id, attempt, sha = (os.environ[k] for k in ("GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT", "GITHUB_SHA"))
    rows = query(f"commits/{sha}/statuses?per_page=100")
    plans = {frozenset(selected), *(members & selected for members in HOSTS.values())}
    matches = []
    for plan in plans:
        if plan:
            result = status(rows, context(run_id, attempt, plan, os.environ["GITHUB_EVENT_NAME"]), sha)
            if result:
                matches.append((plan, result))
    if len(matches) > 1:
        raise ValueError("Conflicting private reservations for one run")
    return matches[0] if matches else None


def wait(selected, claimed=None, *, lookup=read, clock=time.monotonic, sleep=time.sleep):
    """The planner waits for a reservation. CI Status waits for its exact result."""
    start = clock()
    while True:
        try:
            result = lookup(selected)
        except (subprocess.SubprocessError, OSError):
            result = None
        if result:
            plan, proof = result
            if claimed is None:
                return plan
            if plan != claimed:
                raise ValueError("Private plan changed during the run")
            if proof != "pending":
                return proof
        if claimed is None and clock() - start >= 45:
            return None
        if clock() - start >= 30 * 60:
            raise TimeoutError("Private result missing after acceptance. Re-run all jobs on hosted runners.")
        sleep(6 if claimed else 3)


def verified(needs, selected):
    """Recheck the exact reservation and reporter before accepting any skipped jobs."""
    gate = needs.pop("private-pr")
    outputs = gate.get("outputs", {})
    if gate["result"] not in ("success", "skipped"):
        raise ValueError("Private verification did not complete")
    claimed = set()
    for host, members in HOSTS.items():
        value = outputs.get(host, "")
        if value:
            if value != "true" or not members & selected:
                raise ValueError("Unexpected private host selection")
            claimed.update(members & selected)
    if not claimed:
        return set(), None
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    if gate["result"] != "success" or not selected <= WORKERS.keys() or not eligible(event, os.environ):
        raise ValueError("Ineligible private evidence")
    main = os.environ["GITHUB_EVENT_NAME"] == "push"
    if main and selected != ci.ALL:
        raise ValueError("A private main run requires the full integration plan")
    proof = wait(selected, claimed)
    if not proof or not re.fullmatch(r"[0-9a-f]{64}", proof):
        raise ValueError("Missing private evidence")
    ref = event["ref"] if main else "refs/heads/" + event["pull_request"]["head"]["ref"]
    history = query("activity?" + urlencode(dict(ref=ref, per_page=100)))
    if main:
        if not trusted_merge(history, event["before"], event["after"], event["sender"]["id"]):
            raise ValueError("Missing trusted main merge")
    else:
        head = event["pull_request"]["head"]
        if not trusted_pushes(history, head["ref"], head["sha"]):
            raise ValueError("Untrusted or superseded PR branch")
    print("Verified private receipt digest", proof, "for", sorted(claimed))
    return claimed, proof


if __name__ == "__main__":
    areas = {k for k, value in json.loads(os.environ["PLAN"]).items() if value == "true"}
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    if areas and areas <= WORKERS.keys() and eligible(event, os.environ):
        claimed = wait(areas)
        if claimed:
            print("Reserved private workers for", sorted(claimed))
            with open(os.environ["GITHUB_OUTPUT"], "a") as out:
                for host, members in HOSTS.items():
                    if claimed & members:
                        print(host + "=true", file=out)
        else:
            print("No private worker accepted this attempt. Running the full hosted plan.")
