"""Read the trusted native verifier's result for this exact PR merge and attempt."""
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
NATIVE = {"android", "ios", "macos"}
JOBS = {"android-test-apks", "android-installed", "ios-build", "ios", "macos"}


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
    return f"native-pr/v1/{run_id}/{attempt}/" + ",".join(sorted(areas))


def status(rows, key, sha):
    # GitHub returns newest first. Ignore statuses from any other principal,
    # including Actions tokens, even if they use the same context name.
    for row in rows:
        if row["context"] == key and (row.get("creator") or {}).get("id") == REPORTER:
            if row["url"] != f"https://api.github.com/repos/{REPOSITORY}/statuses/{sha}":
                raise ValueError("Unexpected native result URL")
            if row["state"] == "pending":
                return "pending"
            report = row["description"] or ""
            if row["state"] == "success" and re.fullmatch(
                    r"Verified [0-9a-f]{64} [1-9][0-9]* passed, [0-9]+ skipped in [0-9]+s", report):
                print(report)
                return report.split()[1]
            raise ValueError("Native verification failed or returned an invalid result")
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
            raise TimeoutError("Native result missing after acceptance. Re-run all jobs on hosted runners.")
        sleep(10 if claimed else 4)


def verified(needs, selected):
    """Consume the bridge separately so protected integration evidence stays unchanged."""
    gate = needs.pop("native-pr")
    areas = selected & NATIVE
    proof = gate.get("outputs", {}).get("proof")
    if gate["result"] not in ("success", "skipped"):
        raise ValueError("Native PR verification did not complete")
    if not proof:
        return set()
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    if (gate["result"] != "success" or not areas or not eligible(event, os.environ)
            or not re.fullmatch(r"[0-9a-f]{64}", proof) or read(areas) != proof):
        raise ValueError("Missing or inconsistent native PR evidence")
    head = event["pull_request"]["head"]
    history = query("activity?" + urlencode(dict(ref="refs/heads/" + head["ref"], per_page=100)))
    if not trusted_pushes(history, head["ref"], head["sha"]):
        raise ValueError("Untrusted or superseded PR branch")
    print("Verified native receipt digest", proof, "for", sorted(areas))
    return areas


if __name__ == "__main__":
    areas = {k for k, value in json.loads(os.environ["PLAN"]).items() if k in NATIVE and value == "true"}
    if areas and eligible(json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text()), os.environ):
        proof = wait(areas)
        if proof:
            print("Controller verified the native receipts. SHA-256", proof)
            with open(os.environ["GITHUB_OUTPUT"], "a") as out:
                print("proof=" + proof, file=out)
        else:
            print("No private worker accepted this attempt. Running the full hosted plan.")
