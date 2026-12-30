"""Read the trusted PR verifier's result for this exact PR merge and attempt."""
import json
import os
from pathlib import Path
import re
import subprocess
import time
from urllib.parse import urlencode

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
JOBS = frozenset({
    "android", "android-arm32", "android-gradle", "android-test-apks", "android-installed",
    "browser-build", "browser", "ios-build", "ios", "macos",
    "rust-core-and-matrix", "rust-histories", "rust-checks",
})


def worker_names(areas):
    return {worker for area in areas for worker in WORKERS[area]}


def eligible(event, env):
    pr = event.get("pull_request", {})
    return (
        env.get("GITHUB_EVENT_NAME") == "pull_request"
        and env.get("GITHUB_REPOSITORY") == REPOSITORY
        and env.get("GITHUB_RUN_ATTEMPT") == "1"
        and env.get("GITHUB_ACTOR") == env.get("GITHUB_TRIGGERING_ACTOR")
        and pr["user"]["id"] in TRUSTED and event["sender"]["id"] in TRUSTED
        and str(event["sender"]["id"]) == env.get("GITHUB_ACTOR_ID")
        and event["repository"]["id"] == REPOSITORY_ID
        and pr["base"]["ref"] == "main"
        and pr["base"]["repo"]["id"] == pr["head"]["repo"]["id"] == REPOSITORY_ID
        and event["action"] in {"opened", "synchronize", "reopened"}
    )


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


def context(run_id, attempt, areas):
    return f"private-pr/v2/{run_id}/{attempt}/" + ",".join(sorted(worker_names(areas)))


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


def read(areas):
    key = context(os.environ["GITHUB_RUN_ID"], os.environ["GITHUB_RUN_ATTEMPT"], areas)
    sha = os.environ["GITHUB_SHA"]
    rows = query(f"commits/{sha}/statuses?per_page=100")
    return status(rows, key, sha)


def wait(areas, lookup=read, clock=time.monotonic, sleep=time.sleep):
    start = clock()
    claimed = False
    while True:
        try:
            result = lookup(areas)
        except (subprocess.SubprocessError, OSError):
            result = None
        if result == "pending" and not claimed:
            print("Private workers accepted", sorted(areas), flush=True)
            claimed = True
        if result and result != "pending":
            return result
        if not claimed and clock() - start >= 45:
            return None
        if clock() - start >= 30 * 60:
            raise TimeoutError("Private result missing after acceptance. Re-run all jobs on hosted runners.")
        sleep(10 if claimed else 4)


def verified(needs, selected):
    """Consume the bridge separately so protected integration evidence stays unchanged."""
    gate = needs.pop("private-pr")
    proof = gate.get("outputs", {}).get("proof")
    if gate["result"] not in ("success", "skipped"):
        raise ValueError("Private PR verification did not complete")
    if not proof:
        return set()
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    if (gate["result"] != "success" or not selected or not selected <= WORKERS.keys()
            or not eligible(event, os.environ) or not re.fullmatch(r"[0-9a-f]{64}", proof)
            or read(selected) != proof):
        raise ValueError("Missing or inconsistent private PR evidence")
    head = event["pull_request"]["head"]
    history = query("activity?" + urlencode(dict(ref="refs/heads/" + head["ref"], per_page=100)))
    if not trusted_pushes(history, head["ref"], head["sha"]):
        raise ValueError("Untrusted or superseded PR branch")
    print("Verified private receipt digest", proof, "for", sorted(selected))
    return selected


if __name__ == "__main__":
    areas = {k for k, value in json.loads(os.environ["PLAN"]).items() if value == "true"}
    if areas and areas <= WORKERS.keys() and eligible(json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text()), os.environ):
        proof = wait(areas)
        if proof:
            print("Controller verified the private receipts. SHA-256", proof)
            with open(os.environ["GITHUB_OUTPUT"], "a") as out:
                print("proof=" + proof, file=out)
        else:
            print("No private worker accepted this attempt. Running the full hosted plan.")
