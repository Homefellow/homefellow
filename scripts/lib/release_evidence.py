"""Verify the exact source, hosted run and reviewed evidence for a pre-tag candidate."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / path) for path in ("scripts/lib", "scripts/contracts", "tools/harness")]
import ci
import continuity
import histories
import receipts
import release_packages as packages
from release_packages import need


# These are obligations of the current product. They cannot be selected by an index.
MOBILE = {"install-upgrade", "offline-restart", "lock-keys", "photo", "file-handoff",
          "alarm-delivery", "background-wake", "accessibility", "model-memory", "audio",
          "calendar-account", "recall", "oldest-os", "current-os"}
APPLE = MOBILE | {"icloud", "share-extension", "camera", "signed-entitlements"}
ANDROID = MOBILE | {"keystore", "no-play-services", "process-death", "resize"}
SUITES = {
    "engineering": ("review", {"compatibility-inventory", "typed-boundary", "shared-components",
                              "module-checks", "contributor-drill", "scale", "test-costs",
                              "fresh-build", "redistribution", "history", "source-hygiene"}),
    "upgrade": ("installed", {"empty", "populated", "oldest", "previous", "direct-upgrade",
                              "interrupted-migration", "pending-offline", "mixed-writers", "safe-refusal",
                              "successor", "retry", "restore-without-source", "partial-backup",
                              "identity", "access-recall", "ask-undo", "compatible-rollback"}),
    "iphone": ("physical", APPLE),
    "ipad": ("physical", APPLE | {"split-view", "shared-screen"}),
    "mac": ("signed", {"install-upgrade", "entitlements", "icloud", "metal", "window-lifecycle",
                       "keyboard", "calendar-account", "device-pair", "interruption", "clock-change",
                       "update-channel", "notarization", "rollback", "signature",
                       *filter(None, (ROOT / "tools/harness/skips-mac.txt").read_text().splitlines())}),
    "android-phone": ("physical", ANDROID),
    "android-tablet": ("physical", ANDROID | {"shared-screen", "frame", "home-app"}),
    "distribution": ("review", {"apple-signers", "android-signers", "bundle-manifest", "version-codes",
                                 "release-settings", "binary-provenance", "model-provenance"}),
    "mixed": ("physical", {"apple-android", "mac-edit", "shared-recall", "photo", "attachment",
                           "offline-rejoin", "permissions", "attribution", "peer-undo", "convergence"}),
    "services": ("integration", {"mailbox", "wake", "relay", "previous-service", "service-failure",
                                 "node-install", "node-version", "node-rollback", "site-config"}),
    "options": ("installed", {"scope-decision", "defaults", "prior-opt-ins", "dormant-workers",
                              "manual-fallback", "auto-add", "webhooks", "calendar-writes",
                              "hub-writes", "hub-correction", "later-edits"}),
    "browser": ("browser", {"previous-bundle", "stored-upgrade", "service-worker-interruption",
                             "quota", "blocked-tab", "model", "visual", "accessibility",
                             "demo-bundle", "iphone-safari",
                             *(f"{engine} | ask-speed | {title}" for engine in receipts.browser_receipts.ENGINES
                               for title in receipts.browser_receipts.OPTIONAL)}),
    "hosted": ("hosted", {"manual-dispatch", "ci-status", "branch-rule", "full-selection"}),
}


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def check_line(version):
    """Allow patches only on explicitly supported lines descended from the shipped tag."""
    branch = git("branch", "--show-current")
    if branch == "main":
        return
    need(branch == "release/1.0" and re.fullmatch(r"1\.0\.[1-9][0-9]*", version),
         "Expected main or a 1.0.x patch on release/1.0")
    patch = int(version.split(".")[-1])
    tags = git("tag", "--list", "v1.0.*").splitlines()
    shipped = [int(tag[5:]) for tag in tags if re.fullmatch(r"v1\.0\.(0|[1-9][0-9]*)", tag)]
    need(shipped and max(shipped) == patch - 1, "Patch must follow the latest shipped 1.0 tag")
    previous = f"refs/tags/v1.0.{patch - 1}"
    need(git("show", previous + ":VERSION") == previous.removeprefix("refs/tags/v"),
         "Previous release tag has a different version")
    ancestor = git("rev-parse", previous + "^{commit}")
    need(ancestor in git("rev-list", "--first-parent", "HEAD^").splitlines(),
         "Previous release must be on the maintenance branch first-parent history")


def source():
    """Repeat after all builds. Fail even when Git would hide changed or new sources."""
    version = (ROOT / "VERSION").read_text().strip()
    number = r"(?:0|[1-9][0-9]*)"
    need(re.fullmatch(rf"{number}\.{number}\.{number}", version), "Invalid VERSION")
    for key in ("IOS_ALLOW_MISSING_CAPABILITIES", "MACOS_ALLOW_NO_ICLOUD", "IOS_SHARE_PROFILE",
                "MACOS_PROVISION_PROFILE", "CODE_SIGNING_ALLOWED", "CODE_SIGNING_REQUIRED",
                "CODE_SIGN_IDENTITY", "HF_BUILD_LABEL", "ORG_GRADLE_PROJECT_skipCore"):
        need(not os.getenv(key), f"Unset {key} for strict preflight")
    for key in ("HF_VERSION_NAME", "ORG_GRADLE_PROJECT_HF_VERSION_NAME"):
        need(os.getenv(key, version) == version, f"Unexpected {key}")
    need(os.getenv("IOS_APS_ENVIRONMENT", "production") == "production", "Unexpected push environment")
    need(os.getenv("HF_CHANNEL", "production") == "production", "Expected production channel")
    check_line(version)
    need(not git("status", "--porcelain=v1", "--untracked-files=all", "--ignore-submodules=none"),
         "Dirty checkout")
    need(all(row.startswith("H ") for row in git("ls-files", "-v", "-z").split("\0") if row),
         "Restore omitted or unchecked files before preflight")
    need(not git("tag", "--list", "v" + version), "Tag already exists")
    changelog = (ROOT / "CHANGELOG.md").read_text()
    section = re.findall(r"^## \[" + re.escape(version) + r"\](?: - \d{4}-\d\d-\d\d)?[ \t]*\n"
                         r"(.*?)(?=^## |\Z)", changelog, re.M | re.S)
    need(len(section) == 1 and re.search(r"^[-*] +\S", section[0], re.M),
         "Need one versioned changelog section with release notes")
    return dict(version=version, revision=git("rev-parse", "HEAD"), tree=git("rev-parse", "HEAD^{tree}"))


def exact(obj, keys, label):
    need(isinstance(obj, dict) and set(obj) == set(keys), f"Missing or unexpected fields in {label}")


def unique(pairs):
    result = dict(pairs)
    need(len(result) == len(pairs), "Duplicate JSON field")
    return result


def read(path):
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def artifact(parent, ref):
    exact(ref, ("path", "sha256"), "artifact")
    path = Path(ref["path"])
    need(path.parts and not path.is_absolute() and ".." not in path.parts, "Unsafe evidence path")
    item = parent / path
    need(item.resolve(strict=True) == item and item.is_file() and item.stat().st_size > 0,
         "Expected a nonempty regular evidence file without links")
    need(digest(item) == ref["sha256"], f"Evidence digest differs for {path}")
    return item


def hosted_files(root):
    """Bind the raw download to the review. The tested bundle has a separate digest."""
    need(root.is_dir() and not root.is_symlink(), "Missing hosted evidence")
    files = {}
    for item in root.rglob("*"):
        need(not item.is_symlink() and (item.is_dir() or item.is_file()), "Invalid hosted file")
        relative = item.relative_to(root)
        if item.is_file() and not (relative.parts[0].startswith("tested-web-") and relative.parts[1:2] == ("dist",)):
            if item.suffix == ".json":
                read(item)
            files[relative.as_posix()] = digest(item)
    return files


def initial(record, candidate, context):
    """Same-build evidence remains separate from installed and historical results."""
    continuity.first_release(candidate["version"])
    origin = continuity.source(candidate["revision"])
    reader = record["candidate"]
    need(record["version"] == 1 and record["kind"] == "first-release-cli"
         and record["predecessor"] is None and record["run"] == context
         and record["plan"] == digest(continuity.PLAN)
         and all(reader[k] == v for k, v in origin.items())
         and all(reader[k] == v for k, v in candidate.items())
         and all(re.fullmatch("[a-f0-9]{64}", d) for d in (record["node"], reader["cli"], reader["mailbox"]))
         and record["passed"] == continuity.FIRST_CHECKS, "Wrong first-release evidence")
    cases = record["fixtures"]
    exact(cases, continuity.homes.CASES, "first-release cases")
    for name, case in {"schema-one": record["schema_one"], **cases}.items():
        exact(case, ("direct",), name)
        result = case["direct"]
        need(result["schema"] == reader["formats"]["schema"] and result["snapshot"],
             f"Missing first-release snapshot for {name}")
    need(cases["empty"]["direct"]["members_after_setup_retry"] == 1
         and cases["interrupted"]["direct"]["pending"] == 1
         and record["schema_one"]["direct"]["held"] == 1
         and record["schema_one"]["direct"]["unsent"] == 11, "Incomplete first-release controls")


def hosted(root, candidate, run):
    """Audit the downloaded manual dispatch with the same checkers as CI Status."""
    exact(run, ("id", "attempt"), "hosted run")
    need(all(re.fullmatch("[1-9][0-9]*", v) for v in run.values()), "Invalid hosted run")
    attempt = run["attempt"]
    revision = candidate["revision"]
    context = dict(run, tree=candidate["tree"])
    status = read(root / f"verified-jobs-{attempt}" / "verified-jobs.json")
    exact(status, ("revision", "run", "jobs"), "verified jobs")
    need(status["revision"] == revision and status["run"] == context, "Different CI run")
    ci.verify(status["jobs"], ci.ALL)
    initial(read(root / f"first-release-{attempt}" / "first.json"), candidate, context)
    histories.verify(root / f"histories-{attempt}", dict(revision=revision, run=run["id"], attempt=attempt))
    folder = root / "receipts"
    receipts.verify(folder, ci.ALL, revision, context, full=True)
    plan = read(folder / f"receipt-{attempt}-browser-plan" / "plan.json")
    lab = root / f"tested-web-{attempt}"
    manifest = read(lab / "client.json")
    fields = ("revision", "run", "source", "node", "wasm", "app")
    need(all(manifest[key] == plan[key] for key in fields), "Browser record differs from test plan")
    packages.browser(lab, plan)
    return plan["app"]


def suites(parent, refs, identity):
    exact(refs, SUITES, "suite inventory")
    for name, (kind, tests) in SUITES.items():
        result = read(artifact(parent, refs[name]))
        exact(result, ("candidate", "suite", "kind", "environment", "operator", "results", "log"), name)
        need(result["candidate"] == identity and result["suite"] == name, f"Stale {name} evidence")
        need(result["kind"] == kind, f"{name} requires {kind} evidence")
        for key in ("environment", "operator"):
            need(isinstance(result[key], str) and result[key].strip(), f"Missing {name} {key}")
        exact(result["results"], tests, f"{name} results")
        for test in tests:
            need(result["results"][test] == "passed", f"Incomplete {name} result for {test}")
        artifact(parent, result["log"])


def verify(path, candidate):
    parent = path.parent
    need(not path.is_symlink() and path.is_file() and not parent.is_relative_to(ROOT),
         "Keep the qualification index outside the repository")
    index = read(path)
    exact(index, ("source", "run", "hosted", "packages", "suites"), "qualification index")
    need(index["source"] == candidate, "Wrong revision, tree or version")
    approval = parent / "review.json"
    need(not approval.is_symlink() and approval.is_file(), "Missing independent review record")
    review = read(approval)
    exact(review, ("reviewer", "decision", "sha256"), "review")
    need(review["decision"] == "approved" and isinstance(review["reviewer"], str) and review["reviewer"].strip()
         and review["sha256"] == digest(path), "Missing approval or changed qualification index")
    run = index["run"]
    need(index["hosted"] == hosted_files(parent / "hosted"), "Changed hosted files")
    browser = hosted(parent / "hosted", candidate, run)
    refs = index["packages"]
    exact(refs, packages.PACKAGES, "candidate packages")
    files = {key: artifact(parent, ref) for key, ref in refs.items()}
    hashes = {key: ref["sha256"] for key, ref in refs.items()}
    need(len(set(hashes.values())) == len(hashes), "Duplicate candidate package")
    packages.verify(files, candidate["version"])
    suites(parent, index["suites"], dict(candidate, run=run, browser=browser, packages=hashes))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    display = parser.add_mutually_exclusive_group()
    display.add_argument("--requirements", action="store_true")
    display.add_argument("--check-line", action="store_true")
    display.add_argument("--hosted-files", type=Path)
    parser.add_argument("index", nargs="?", type=Path)
    args = parser.parse_args()
    if args.check_line:
        check_line((ROOT / "VERSION").read_text().strip())
        return
    if args.hosted_files:
        print(json.dumps(hosted_files(args.hosted_files), sort_keys=True, indent=2))
        return
    if args.requirements:
        print(json.dumps({name: dict(kind=kind, tests=sorted(tests)) for name, (kind, tests) in SUITES.items()},
                         sort_keys=True, indent=2))
        return
    if not args.index or not args.index.is_absolute():
        parser.error("pass the absolute path to the private qualification index")
    candidate = source()
    verify(args.index, candidate)
    need(candidate == source(), "Source changed during evidence checks")
    print("Verified pre-tag inputs", candidate["revision"], candidate["tree"], digest(args.index))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, TypeError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(f"Strict preflight failed: {error}")
