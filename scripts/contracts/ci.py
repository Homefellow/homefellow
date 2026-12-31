"""Select affected jobs from the actual merge tree and audit the final CI result."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

JOBS = {
    "rust-core-and-matrix": "rust",
    "rust-histories": "rust",
    "rust-checks": "rust",
    "browser-build": "browser",
    "browser": "browser",
    "android": "android",
    "android-arm32": "android",
    "android-gradle": "android",
    "android-test-apks": "android",
    "android-installed": "android",
    "ios-build": "ios",
    "ios": "ios",
    "macos": "macos",
}
ALL = frozenset(JOBS.values())

# These guides have no build or test consumers outside Fast Gate. Hygiene still scans tracked files.
MAIN_GUIDES = frozenset({
    "AGENTS.md", "CLAUDE.md", "CONTRIBUTING.md", "README.md",
    ".github/PULL_REQUEST_TEMPLATE.md",
    "docs/environments.md", "docs/qualification.md", "docs/releases.md", "docs/rules.md",
    "services/links/README.md",
})
GUIDES = MAIN_GUIDES | frozenset({
    # Reviewed notes only. A new or renamed file needs its own consumer check.
    "docs/adr/001-custom-change-log-sync.md",
    "docs/adr/002-household-custody-and-mailbox.md",
    "docs/adr/003-iroh-side-by-side-joining.md",
    "docs/adr/004-family-screen.md",
    "docs/adr/005-native-first-chrome.md",
    "docs/adr/006-unified-bento-today.md",
    "docs/adr/007-local-voice-ask.md",
    "docs/adr/008-ask-v1-agent-tooling.md",
    "docs/adr/009-works-everywhere-better-where-it-can.md",
    "docs/adr/010-chore-earnings-across-person-merges.md",
    "docs/research/frame-devices.md",
})


def consumers(path):
    # Only narrow known independent inputs. Browser inventory reads native sources.
    if path.startswith(("apps/ios/", "apps/macos/", "apps/apple/")):
        return {"ios", "macos", "browser"}
    if path.startswith("apps/android/"):
        return {"android", "browser"}
    if path.startswith("apps/web/") or path in ("docs/ffi.md", "docs/app.md"):
        return {"browser"}
    if path in GUIDES:
        return set()
    return ALL


def select(paths, *, base=None, head=None):
    selected = set()
    for path in paths:
        jobs = consumers(path)
        print(f"{path!r} -> {', '.join(sorted(jobs)) or 'fast checks only'}", file=sys.stderr)
        selected.update(jobs)
    if not paths:
        print("No reliable change set. Running all jobs.", file=sys.stderr)
        return ALL
    if selected and GUIDES.intersection(paths):
        print("Mixed guide and other inputs. Running all jobs.", file=sys.stderr)
        return ALL
    if not selected and base and not all(ordinary_guides(paths, tree) for tree in (base, head)):
        print("Expected regular guides in both trees. Running all jobs.", file=sys.stderr)
        return ALL
    return selected


def changed(base, head=None):
    # A rename across clients affects both of them. Preserve spaces and newlines.
    diff = subprocess.check_output(
        ["git", "diff", "--no-renames", "--ignore-submodules=none", "--name-only", "-z",
         base, *([head] if head else []), "--"]
    )
    return [os.fsdecode(p) for p in diff.split(b"\0") if p]


def main_base(revision):
    """Return the exact prior main from an ordinary protected integration push."""
    try:
        event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
        return push_base(event, os.environ, revision)
    except (KeyError, OSError, TypeError, ValueError):
        return None


def push_base(event, env, revision):
    ref = "refs/heads/main"
    repository = event["repository"]
    if (env.get("GITHUB_REF_PROTECTED") == "true" and env.get("GITHUB_REF") == ref
            and event["ref"] == ref and event["after"] == revision == event["head_commit"]["id"]
            and all(event[key] is False for key in ("created", "deleted", "forced"))
            and env.get("GITHUB_REPOSITORY") and repository["full_name"] == env["GITHUB_REPOSITORY"]
            and repository["private"] is False
            and repository["fork"] is False and str(repository["id"]) == env["GITHUB_REPOSITORY_ID"]
            and re.fullmatch("[0-9a-f]{40}", event["before"])):
        return event["before"]
    return None


def reviewed_merge(base, revision):
    """The previous main and the reviewed tip must be the only parents of this exact tree."""
    merge = subprocess.check_output(["git", "rev-list", "--parents", "-1", "HEAD"], text=True).split()
    if len(merge) != 3 or merge[:2] != [revision, base]:
        return False
    trees = subprocess.check_output(["git", "rev-parse", "HEAD^{tree}", "HEAD^2^{tree}"], text=True).split()
    return len(trees) == 2 and trees[0] == trees[1]


def main_selection(base, revision):
    # Never reuse platform-specific PR exclusions for an integration push.
    if not reviewed_merge(base, revision):
        return ALL
    paths = changed(base, revision)
    if not paths or not set(paths) <= MAIN_GUIDES:
        return ALL
    return select(paths, base=base, head=revision)


def ordinary_guides(paths, tree):
    # Exclude adds, deletes, renames, mode changes and symlinks, including
    # a rename between two reviewed paths. Hygiene scans text only.
    if tree is None:  # Local focus includes unstaged changes and deletions.
        for name in paths:
            path = Path(name)
            if (path.is_symlink() or not path.is_file() or path.stat().st_mode & 0o100
                    or not guide_text(path.read_bytes())):
                return False
        return True
    entries = subprocess.check_output(["git", "ls-tree", "-z", tree, "--", *paths])
    regular = {os.fsdecode(row.split(b"\t", 1)[1]) for row in entries.split(b"\0")
               if row.startswith(b"100644 blob ")}
    if regular != set(paths):
        return False
    return all(guide_text(subprocess.check_output(["git", "cat-file", "blob", f"{tree}:{path}"]))
               for path in paths)


def guide_text(data):
    try:
        return b"\0" not in data and bool(data.decode("utf-8").strip())
    except UnicodeDecodeError:
        return False


def selection():
    event = os.environ.get("GITHUB_EVENT_NAME")
    revision = os.environ.get("GITHUB_SHA")
    if event == "merge_group":
        group = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())["merge_group"]
        base = group["base_sha"]
        if (not re.fullmatch("[0-9a-f]{40}", base) or not re.fullmatch("[0-9a-f]{40}", revision)
                or group["head_sha"] != revision or group["head_ref"] != os.environ["GITHUB_REF"]
                or base == revision or not group["head_ref"]
                or subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() != revision):
            raise ValueError("Queue event does not match the candidate")
        subprocess.run(["git", "merge-base", "--is-ancestor", base, revision], check=True)
        # A group may contain multiple PRs. HEAD^ sees only the final addition.
        return select(changed(base, revision), base=base, head=revision)
    if event == "pull_request":
        base = os.environ.get("PR_BASE")
        if not base or not revision:
            raise ValueError("Missing pull request merge inputs")
    elif event == "push":
        base = main_base(revision)
    else:
        return ALL
    if not base or not revision:
        return ALL
    if event == "push":
        return main_selection(base, revision)
    merge = subprocess.check_output(["git", "rev-list", "--parents", "-1", "HEAD"], text=True).split()
    if merge != [revision, base, os.environ.get("PR_HEAD")]:
        raise ValueError("Pull request event does not match the tested merge")
    return select(changed(base, revision), base=base, head=revision)


def outputs(selected):
    return {area: str(area in selected).lower() for area in sorted(ALL)}


def verify(needs, selected, *, external_jobs=frozenset()):
    expected = {"changes": "success", "fast-gate": "success", "submissions": "success"}
    expected.update({
        job: "success" if area in selected and job not in external_jobs else "skipped"
        for job, area in JOBS.items()
    })
    if set(needs) != set(expected):
        raise ValueError(f"unexpected or missing jobs: {set(needs) ^ set(expected)}")
    for job, wanted in expected.items():
        actual = needs[job].get("result")
        if actual != wanted:
            raise ValueError(f"{job}: expected {wanted}, got {actual}")
    if needs["changes"].get("outputs") != outputs(selected):
        raise ValueError("missing or inconsistent planner outputs")


def verified_jobs(needs, selected, *, external_jobs=frozenset()):
    """Retain the planner and required outcomes without exporting other job outputs."""
    verify(needs, selected, external_jobs=external_jobs)
    results = {name: {"result": job["result"]} for name, job in needs.items()}
    results["changes"]["outputs"] = needs["changes"]["outputs"]
    return results


def split_ios(event, ref):
    return event == "pull_request" or (event == "push" and ref == "refs/heads/main")


def decision_file(event, ref):
    """Keep main integration results separate from full release evidence."""
    if event in ("workflow_dispatch", "schedule"):
        return "verified-jobs.json"
    if event == "push" and ref == "refs/heads/main":
        return "integration.json"
    return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("plan", "verify"))
    args = parser.parse_args()
    selected = selection()
    if args.mode == "plan":
        with open(os.environ["GITHUB_OUTPUT"], "a") as output:
            for area, value in outputs(selected).items():
                print(f"{area}={value}", file=output)
    else:
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        import private_pr
        needs = json.loads(os.environ["CI_NEEDS"])
        external, proof = private_pr.verified(needs, selected)
        covered = {job for job in private_pr.JOBS if JOBS[job] in external}
        jobs = verified_jobs(needs, selected, external_jobs=covered)
        sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools/harness"))
        from fixtures import ci_run
        from receipts import verify as verify_receipts
        revision = os.environ["GITHUB_SHA"]
        run = ci_run(revision)
        event = os.environ["GITHUB_EVENT_NAME"]
        full = event in ("workflow_dispatch", "schedule")
        verify_receipts(Path("receipts"), selected - external, revision, run,
                        full=full, split_ios=split_ios(event, os.environ.get("GITHUB_REF")))
        if not selected:
            message = ("Guide-only checks passed. No platform or household tests ran. "
                       "This result provides no evidence for earlier code, promotion or release.")
            print(message)
            if os.environ.get("GITHUB_STEP_SUMMARY"):
                with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
                    print(message, file=summary)
        decision = decision_file(event, os.environ.get("GITHUB_REF"))
        if decision:
            path = Path(os.environ["RUNNER_TEMP"]) / decision
            record = dict(revision=revision, run=run, jobs=jobs)
            if external:
                record["private"] = dict(areas=sorted(external), digest=proof)
            with path.open("x") as out:
                json.dump(record, out, sort_keys=True)
        print("Verified required results, receipts and explicit exclusions.")


if __name__ == "__main__":
    main()
