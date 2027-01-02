"""Run the first useful checks in a trusted development checkout. Never emits CI decisions."""
import argparse
from collections import defaultdict
import contextlib
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import signal
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "scripts/contracts"))
sys.path.insert(0, str(HERE / "learning"))
import focus
import learn
import mac_focus
import rust_focus

# Use the existing checked runners. The two mutation experiments build private
# variants and are deliberately separate from the per-edit loop.
MANUAL = {"mutations", "preview-author"}
SPEC = re.compile(r"apps/web/tests/([a-z0-9-]+\.spec\.ts)")
IOS = re.compile(r"apps/ios/(UITests|Tests|Screens/.+)/([A-Za-z0-9_]+Tests)\.swift")
SWIFT = {
    "apps/ios/Screens/Home/Add/": ("HouseholdRoute", "HouseholdSave"),
    "apps/ios/Screens/Home/": ("HouseholdForm", "HouseholdRoute", "HouseholdSave"),
    "apps/ios/Screens/Today/Event": ("Event",),
    "apps/ios/Screens/Today/Today": ("Today",),
    "apps/ios/Screens/Lists/": ("ListEntry",),
    "apps/ios/Tests/MountedScreen.swift": ("HouseholdRoute", "HouseholdForm", "HouseholdSave", "Today",
                                           "Event", "ListEntry"),
}
WEB = {
    "apps/web/ui/labSession.ts": "sample-reset.spec.ts",
    "apps/web/ui/labControls.tsx": "sample-reset.spec.ts",
    "apps/web/ui/labPanes.tsx": "sample-reset.spec.ts",
    "apps/web/ui/labWarnings.tsx": "sample-reset.spec.ts",
    "apps/web/ui/recoverySettings.tsx": "recovery.spec.ts",
}
JOURNEY_RUNNER = ["node", str(HERE / "journeys.mjs")]
KOTLIN = re.compile(r"apps/android/app/src/(main|test)/java/(org/homefellow/app/(?:\w+/)*)(\w+)\.kt")


def jvm_suite(path):
    """Select only a conventional whole JUnit class in the same package."""
    match = KOTLIN.fullmatch(path)
    if not match or not Path(path).is_file() or Path(path).is_symlink():
        return None
    tree, folder, stem = match.groups()
    name = stem + "Test" if tree == "main" else stem
    file = Path(f"apps/android/app/src/test/java/{folder}{name}.kt")
    if not name.endswith("Test") or not file.is_file() or file.is_symlink():
        return None
    package = folder.rstrip("/").replace("/", ".")
    text = file.read_text()
    methods = re.findall(r"^    @Test(?:\(expected = \w+::class\))?\s+fun (\w+)\(\)", text, re.M)
    if (not methods or len(methods) != text.count("@Test") or "@Ignore" in text
            or (tree == "main" and re.findall(r"^package (\S+)$", Path(path).read_text(), re.M) != [package])
            or re.findall(r"^package (\S+)$", text, re.M) != [package]
            or re.findall(r"^class (\w+)\s*\{", text, re.M) != [name]):
        return None
    return dict(name="android-jvm", suite=package + "." + name, cases=sorted(methods))


def jvm_passed(path, previous, job):
    if path.is_symlink() or not path.is_file():
        return False
    try:
        # A chmod or touch changes file metadata without running any tests.
        data = path.read_bytes()
        if data == previous:
            return False
        root = ET.fromstring(data)
    except (OSError, ET.ParseError):
        return False
    tests = root.findall("testcase")
    return (root.tag == "testsuite" and root.get("name") == job["suite"]
            and root.get("tests") == str(len(tests)) and bool(tests)
            and all(root.get(key) == "0" for key in ("skipped", "errors", "failures"))
            and all(test.get("classname") == job["suite"] and not len(test) for test in tests)
            and sorted(test.get("name", "") for test in tests) == job["cases"])


# Only narrow a test file if it follows the suite's indentation convention
# and nothing outside the bodies changed. Keep declarations in the comparison.
BODY = re.compile(r"^(    func (test\w+)\(\)[^{\n]*\{\n)((?:(?:        [^\n]*)?\n)*)^    \}$", re.M)


def edited_tests(before, after, names):
    if BODY.sub(r"\1}", before) != BODY.sub(r"\1}", after):
        return names
    old, new = ([m.groups() for m in BODY.finditer(source)] for source in (before, after))
    if [name for _, name, _ in new] != names or len(old) != len(new):
        return names
    return [b[1] for a, b in zip(old, new) if a != b] or names


def swift_cases(path, base=None):
    match = IOS.fullmatch(path)
    file = Path(path)
    if not match or not file.is_file() or file.is_symlink():
        return []
    target = "HomefellowUITests" if match[1] == "UITests" else "HomefellowTests"
    source = file.read_text()
    classes = re.findall(r"\bclass (\w+)\s*:\s*XCTestCase\b", source)
    if classes != [match[2]]:
        return []
    names = re.findall(r"^\s*func (test\w+)\(\)", source, re.M)
    if base and names:
        previous = subprocess.run(["git", "show", f"{base}:{path}"], capture_output=True)
        if previous.returncode == 0:
            names = edited_tests(previous.stdout.decode(), source, names)
    return [f"{target}/{match[2]}/{name}" for name in names]


def web_journeys():
    # An installed watcher may serve older checkouts without this map.
    file = HERE / "journeys.json"
    if not file.exists():
        return {}
    try:
        mapping = json.loads(file.read_bytes(), object_pairs_hook=learn.unique_fields)
        if not isinstance(mapping, dict) or not mapping:
            raise ValueError
        for source, test in mapping.items():
            if (not re.fullmatch(r"(?:[\w-]+/)*[\w-]+\.tsx?", source) or not isinstance(test, str)
                    or not re.fullmatch(r"[a-z0-9-]+\.spec\.ts › [^\r\n\0]+", test)):
                raise ValueError
    except (OSError, ValueError) as error:
        raise ValueError(f"Invalid browser selection. Check {file}.") from error
    return mapping


def plan(paths, base=None):
    """Keep a changed file's own tests even if a prior failure points elsewhere."""
    hints = learn.recommend(paths)
    swift, specs = set(), set()
    rust = set()
    mac = set()
    jvm = {}
    journeys = set()
    web = web_journeys()
    checks = set()
    unmapped = []
    for path in paths:
        selected = focus.suggestions([path]) - MANUAL - {"guards"}
        checks.update(selected)
        if not selected and (cases := rust_focus.select(path)):
            rust.update(cases)
            continue
        if path.startswith("apps/macos/"):
            supported, complete = mac_focus.scope(path, base)
            if supported:
                mac.add(path)
            if not complete:
                unmapped.append(path)
            continue
        if suite := jvm_suite(path):
            jvm[suite["suite"]] = suite
            continue
        if path.startswith("apps/android/app/src/test/") and path.endswith(".kt"):
            # An existing single-method shortcut cannot cover edits to
            # other methods in an unrecognized or disabled test class.
            unmapped.append(path)
            continue
        spec = SPEC.fullmatch(path)
        example = web.get(path.removeprefix("apps/web/ui/")) if path.startswith("apps/web/ui/") else None
        if example or path in WEB:
            if path in WEB:
                specs.add(WEB[path])
            if not Path(path).is_file() or Path(path).is_symlink():
                unmapped.append(path)
            elif example:
                journeys.add(example)
            continue
        if spec and Path(path).is_file() and not Path(path).is_symlink():
            specs.add(spec[1])
            continue
        cases = swift_cases(path, base)
        if not cases and path.endswith(".swift") and not path.endswith("Tests.swift"):
            for prefix, suites in SWIFT.items():
                if path.startswith(prefix):
                    for suite in suites:
                        cases.extend(swift_cases(f"apps/ios/Tests/{suite}MountedTests.swift"))
                    break
        swift.update(cases)
        if not cases and (not selected or IOS.fullmatch(path) or spec):
            unmapped.append(path)

    priority = set()
    for hint in hints:
        runner, case = hint["runner"], hint["test"]
        if runner == "xctest":
            swift.add(case)
            priority.add(case)
        elif runner == "playwright" and (match := SPEC.fullmatch(case)):
            specs.add(match[1])
            priority.add("browser")
        elif runner == "rust" and case in learn.RUST:
            check = learn.RUST[case]
            if check == "rust-core":
                rust.add(case)
                priority.add(check)
            elif check not in MANUAL:
                checks.add(check)
                priority.add(check)

    # Run each case once on a supported simulator. The complete complementary
    # phone/tablet inventory is still mandatory in CI.
    devices = defaultdict(list)
    skips = {d: set(Path(f"tools/harness/skips-{d}.txt").read_text().splitlines()) for d in ("phone", "tablet")}
    for case in sorted(swift, key=lambda case: (case not in priority, case)):
        _, suite, method = case.split("/")
        key = f"{suite}/{method}()"
        device = "tablet" if key in skips["phone"] else "phone"
        if key in skips[device]:
            raise ValueError(f"Both devices skip {case}")
        group = "household" if suite == "HouseholdEntryUITests" else "rest"
        devices[(device, group)].append(case)
    jobs = [jvm[key] for key in sorted(jvm)]
    if rust:
        jobs.append(dict(name="rust-core", cases=sorted(rust)))
    if mac:
        jobs.append(dict(name="mac-portable", paths=sorted(mac)))
    for (device, group), cases in devices.items():
        name = f"ios-{device}-{group}"
        if priority.intersection(cases):
            priority.add(name)
        jobs.append(dict(name=name, device=device, cases=cases))
    if specs or journeys:
        browser = dict(name="browser", specs=sorted(specs))
        if journeys:
            browser["journeys"] = sorted(journeys)
        jobs.append(browser)
        # The full spec runner also verifies these exact named journeys.
        for file, shortcut in (("entry.spec.ts", "entry"), ("service.spec.ts", "visit")):
            if file in specs:
                checks.discard(shortcut)
    jobs.extend(dict(name=name) for name in sorted(checks))
    jobs.sort(key=lambda job: (job["name"] not in priority,
                               job["name"] != "rust-core" and job["name"] not in focus.RUST))
    if unmapped:
        jobs.append(dict(name="guards"))
    return dict(jobs=jobs, unmapped=unmapped, hints=hints)


def commands(job, ios_runner):
    name = job["name"]
    if name == "rust-core":
        return [rust_focus.command(job["cases"])]
    if name == "mac-portable":
        return [[sys.executable, "-IBu", str(HERE / "mac_focus.py"), *job["paths"]]]
    if name == "android-jvm":
        return [["scripts/test.sh", "android", "--tests", job["suite"]]]
    if name == "browser":
        if not job.get("journeys") and not job["specs"]:
            raise ValueError("No browser checks selected")
        steps = [["npm", "--prefix", "apps/web", "run", "build"]]
        if job.get("journeys"):
            steps.append([*JOURNEY_RUNNER, *job["journeys"]])
        if job["specs"]:
            steps.append(["npm", "--prefix", "apps/web", "run", "test:smoke", "--", "files", *job["specs"]])
        return steps
    if name.startswith("ios-"):
        if not ios_runner:
            return []
        return [[sys.executable, "-IBu", str(ios_runner), "focus", job["device"], *job["cases"], "--snapshot"]]
    if name not in focus.COMMANDS or name in MANUAL:
        raise ValueError("Unknown edit check")
    return [[sys.executable, "-IBu", str(HERE / "verify.py"), "--check", name]]


def apple_inputs_present():
    # The external helper snapshots edits to tracked files only. Newly
    # created inputs must never receive credit for testing the old app.
    new = subprocess.check_output(["git", "ls-files", "--others", "--exclude-standard", "-z"])
    return all(name.startswith((b"tools/verification/", b"crates/sim/tests/"))
               for name in new.split(b"\0") if name)


def snapshot(base):
    """Hash changed contents as well as names, including unstaged and new files."""
    head = focus.resolve("HEAD")
    paths = focus.inputs(None, base)
    return head, fingerprint(paths), paths


def fingerprint(paths):
    stamp = hashlib.sha256()
    for path in paths:
        p = Path(path)
        stamp.update(os.fsencode(path) + b"\0")
        try:
            if p.is_symlink():
                stamp.update(b"link" + os.fsencode(os.readlink(p)))
            elif p.is_file():
                stamp.update(str(p.stat().st_mode).encode())
                with p.open("rb") as src:
                    stamp.update(hashlib.file_digest(src, "sha256").digest())
            else:
                stamp.update(b"removed")
        except FileNotFoundError:
            stamp.update(b"changing")
        stamp.update(b"\0")
    return stamp.hexdigest()


def cancel(child):
    # A test runner often owns other processes, such as a local HTTP server.
    try:
        os.killpg(child.pid, signal.SIGTERM)
        child.wait(timeout=3)
    except subprocess.TimeoutExpired:
        pass
    except ProcessLookupError:
        return
    try:
        os.killpg(child.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    child.wait()


def local_learning(path, job, code, revision, changed, source):
    if not source or not revision or os.getenv("HF_VERIFY_LEARN") != "1" or os.getenv("CI"):
        return
    name = job["name"]
    if "device" in job:
        runner, expected = "xctest", job["cases"]
    elif name == "rust-core":
        runner, expected = "rust", job["cases"]
    elif name in focus.RUST:
        runner, expected = "rust", focus.RUST[name][2]
    else:
        runner, expected = "playwright", job.get("specs", ())
    try:
        for row in learn.observe(path, runner=runner, exit_code=code, revision=revision,
                                 source=source, expected=expected, current=lambda: not changed()):
            print(json.dumps({"observation": row}), flush=True)
    except (OSError, ValueError):
        print("No usable local learning evidence from this command.", flush=True)


def run_command(cmd, job, changed, revision=None, source=None):
    apple = "device" in job
    if apple and not apple_inputs_present():
        print("Untracked inputs would be missing from the iOS snapshot.", flush=True)
        return "incomplete"
    print("Running", shlex.join(cmd), flush=True)
    # Keep focused Rust and XCTest evidence only until the command returns.
    # Other checks stream their output and handle their own reports.
    diagnose = apple or job.get("name") in focus.RUST or job.get("name") == "rust-core"
    named = cmd[:2] == JOURNEY_RUNNER
    if job.get("name") == "android-jvm":
        report = focus.REPORT.with_name("TEST-" + job["suite"] + ".xml")
        previous = report.read_bytes() if report.is_file() and not report.is_symlink() else None
    browser = named or job.get("name") in {"entry", "visit"} or "test:smoke" in cmd
    with tempfile.NamedTemporaryFile() as output, tempfile.TemporaryDirectory() as folder:
        env = os.environ.copy()
        env.pop("HF_VERIFY_PLAYWRIGHT", None)
        playwright = Path(folder) / "cases.json"
        observe = revision and os.getenv("HF_VERIFY_LEARN") == "1"
        if browser and (named or observe) and not os.getenv("CI"):
            env["HF_VERIFY_PLAYWRIGHT"] = str(playwright)
        if apple:
            env["HF_WATCH_HEAD"] = focus.resolve("HEAD")
        try:
            child = subprocess.Popen(cmd, start_new_session=True, stdout=output if diagnose else None, env=env)
        except OSError as error:
            print(f"Could not start {job['name']}.", error, flush=True)
            return "incomplete"
        try:
            while child.poll() is None:
                try:
                    child.wait(timeout=0.6)
                except subprocess.TimeoutExpired:
                    if changed():
                        return "superseded"
        finally:
            if child.poll() is None:
                cancel(child)
        if changed():
            return "superseded"
        if child.returncode == 2 and (job.get("name") == "mac-portable" or "--check" in cmd):
            return "incomplete"
        if diagnose:
            output.seek(0)
            log = output.read().decode(errors="replace")
            print(log, end="", flush=True)
            if child.returncode:
                for row in learn.inspect(Path(output.name)):
                    print(json.dumps(dict(row, replay=learn.replay_commands(row))), flush=True)
        if job.get("name") == "rust-core" and child.returncode == 0 and not rust_focus.passed(log, job["cases"]):
            print("Missing or incomplete Rust core results.", flush=True)
            return "incomplete"
        if apple:
            if child.returncode == 75:
                return "busy"
            # The installed helper checks each identifier, status and target.
            count = re.findall(r"^Verified focused cases only \{'Passed': (\d+)\} in ", log, re.M)
            if child.returncode == 0 and count != [str(len(job["cases"]))]:
                print("Missing or incomplete focused iOS receipt.", flush=True)
                return "incomplete"
        if job.get("name") == "android-jvm" and child.returncode == 0 and not jvm_passed(report, previous, job):
            print("Missing, stale or incomplete Android results for", job["suite"], flush=True)
            return "incomplete"
        if named:
            job = dict(job, specs=[title.split(" › ")[0] for title in job["journeys"]])
            if child.returncode and playwright.is_file():
                try:
                    for row in learn.inspect(playwright):
                        print(json.dumps(dict(row, replay=learn.replay_commands(row))), flush=True)
                except (OSError, ValueError, KeyError, AttributeError, TypeError):
                    print("No usable browser report. See the failing command above.", flush=True)
        if diagnose or playwright.is_file():
            local_learning(Path(output.name) if diagnose else playwright, job, child.returncode, revision, changed, source)
        if changed():
            return "superseded"
        return "failed" if child.returncode else "passed"


def metrics():
    if os.getenv("HF_VERIFY_METRICS") == "1" and not os.getenv("CI") and not os.getenv("GITHUB_ACTIONS"):
        sys.path.insert(0, str(HERE / "throughput"))
        try:
            import throughput
            return throughput
        finally:
            sys.path.pop(0)
    return None


def job_id(job):
    return job["name"], job.get("suite")


def prioritize(report, recent, base):
    """The cumulative diff can still contain checks for an earlier, unrelated edit."""
    active = {job_id(job): job for job in plan(recent, base)["jobs"] if job["name"] != "guards"}
    report["jobs"].sort(key=lambda job: job_id(job) not in active)
    return active


def timely(job, cmd, active, last):
    if job["name"] == "guards":
        return False
    target = job if active is None else active.get(job_id(job))
    if not target:
        return False
    if job["name"] == "browser":
        # A quick interaction for an older change can precede the latest edit's full spec.
        return bool(target.get("journeys")) if cmd[:2] == JOURNEY_RUNNER else "test:smoke" in cmd
    return last


def execute(report, ios_runner, changed, *, revision=None, watch=False, observed=None, notify=None,
            edit=None, active=None):
    start = time.monotonic()
    recorder = metrics()
    source = None
    if revision and os.getenv("HF_VERIFY_LEARN") == "1" and not os.getenv("CI"):
        try:
            source = learn.source_id(ROOT)
        except (ValueError, OSError):
            print("Source identity unavailable. Skipping local learning.", flush=True)
    pending = []
    for job in report["jobs"]:
        name = job["name"]
        commands_for_job = commands(job, ios_runner)
        if not commands_for_job:
            pending.append(name)
            print(f"Pending {name}. Set --ios-runner to a trusted local helper.", flush=True)
            continue
        if notify:
            notify("running", name)
        for cmd in commands_for_job:
            if changed():
                return "superseded"
            result = run_command(cmd, job, changed, revision, source)
            if result == "busy":
                pending.append(name)
                print(f"Pending {name}. No simulator available.", flush=True)
                break
            if observed is not None and timely(job, cmd, active, cmd == commands_for_job[-1]):
                if recorder:
                    elapsed = time.monotonic() - observed
                    recorder.feedback(elapsed, result, watch=watch)
                    if edit:
                        recorder.edit_result(edit, elapsed, result)
                observed = None
            if result != "passed":
                print(f"{name} {result} after {time.monotonic() - start:.2f}s.", flush=True)
                return result
    if report["unmapped"]:
        print("No focused mapping. Broader checks still needed for", *map(repr, report["unmapped"]), flush=True)
    if pending or report["unmapped"] or not report["jobs"]:
        return "incomplete"
    print(f"Selected checks passed in {time.monotonic() - start:.2f}s. Full CI still required.", flush=True)
    return "passed"


def revision_id(version, base):
    return hashlib.sha256(f"{base}/{version[0]}/{version[1]}".encode()).hexdigest()


def watch_dir():
    return Path(subprocess.check_output(["git", "rev-parse", "--absolute-git-dir"], text=True).strip())


@contextlib.contextmanager
def watch_lock(folder):
    # Each linked worktree has its own private Git directory.
    fd = os.open(folder / "homefellow-verify.lock", os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield
    finally:
        os.close(fd)


def publish(folder, base, version, status, job=None, unmapped=0):
    record = dict(base=base, head=version[0], revision=revision_id(version, base),
                  status=status, job=job, unmapped=unmapped)
    with tempfile.NamedTemporaryFile(mode="w", dir=folder, delete=False) as output:
        json.dump(record, output)
    os.replace(output.name, folder / "homefellow-verify.json")


def status(folder):
    try:
        with watch_lock(folder):
            print("No active verification watcher in this worktree.")
            return 2
    except BlockingIOError:
        pass
    try:
        record = json.loads((folder / "homefellow-verify.json").read_bytes())
    except FileNotFoundError:
        print("Watcher starting. No current result.")
        return 2
    base = focus.resolve(record["base"])
    if record["revision"] != revision_id(snapshot(base), base):
        print("Source changed. Waiting for the current result.")
        return 3
    print(json.dumps(record, sort_keys=True))
    return {"passed": 0, "failed": 1, "superseded": 3}.get(record["status"], 2)


def verify(args):
    if args.status:
        return status(watch_dir())
    base = focus.resolve(args.base)
    requested = focus.inputs(args.path, base, include_new=True) if args.path else None
    if not args.watch:
        return loop(args, base, requested)
    folder = watch_dir()
    try:
        with watch_lock(folder):
            (folder / "homefellow-verify.json").unlink(missing_ok=True)
            return loop(args, base, requested, folder)
    except BlockingIOError:
        print("Verification is already watching this worktree. Use --status.")
        return 2


def loop(args, base, requested, folder=None):
    last = None
    previous = {}
    while True:
        version = snapshot(base)
        observed = time.monotonic()
        edit = None
        active = None
        if args.watch:
            if last == version:
                time.sleep(1)
                continue
            if not version[2]:
                last = version
                previous = {}
                publish(folder, base, version, "clean")
                print("Worktree clean relative to base. No checks pending.", flush=True)
                continue
            publish(folder, base, version, "waiting")
            time.sleep(0.7)
            if snapshot(base) != version:
                last = None
                continue
        try:
            if args.watch:
                current = {path: fingerprint([path]) for path in version[2]}
                recent = [path for path, value in current.items() if previous.get(path) != value]
                previous = current
                if recorder := metrics():
                    product = [path for path in recent if recorder.PRODUCT.fullmatch(path)]
                    if product:
                        recent = product
                        product_state = [(p, v) for p, v in current.items() if recorder.PRODUCT.fullmatch(p)]
                        edit = recorder.stable_edit(folder, product, product_state, observed)
            report = plan(requested or version[2], None if requested else base)
            if args.watch and recent != version[2]:
                active = prioritize(report, recent, base)
        except (OSError, ValueError) as error:
            if not args.watch:
                raise
            print("Verification incomplete.", error, flush=True)
            publish(folder, base, version, "incomplete", unmapped=len(version[2]))
            if recorder := metrics():
                recorder.finished("incomplete", watch=True)
                if edit:
                    recorder.edit_result(edit, time.monotonic() - observed, "incomplete", gaps=True)
            last = version
            continue
        revision = revision_id(version, base)
        print(json.dumps(dict(report, head=version[0], changes=version[1], revision=revision),
                         sort_keys=True), flush=True)
        if args.plan:
            return 0

        def changed():
            return snapshot(base) != version

        active_job = None

        def notify(state, job=None):
            nonlocal active_job
            if state == "running":
                active_job = job
            if folder:
                publish(folder, base, version, state, job, len(report["unmapped"]))

        result = execute(report, args.ios_runner, changed, revision=revision, watch=args.watch,
                         observed=observed, notify=notify, edit=edit, active=active)
        if changed():
            result = "superseded"
        if recorder := metrics():
            recorder.finished(result, watch=args.watch)
            if edit:
                recorder.edit_result(edit, time.monotonic() - observed, result, gaps=report["unmapped"])
        notify(result, active_job if result == "failed" else None)
        print(f"Verification {result} for {revision[:12]}", flush=True)
        if not args.watch:
            return {"passed": 0, "failed": 1, "incomplete": 2, "superseded": 3}[result]
        last = None if result == "superseded" else version


def main():
    os.chdir(ROOT)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", help="fixed comparison commit (default HEAD at startup)")
    parser.add_argument("--path", action="append", help="one tracked or non-ignored new file, repeatable for a single run")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--watch", action="store_true", help="recheck after edits, cancel superseded work")
    mode.add_argument("--status", action="store_true", help="check the watcher result against the current tree")
    mode.add_argument("--plan", action="store_true", help="print JSON only")
    parser.add_argument("--ios-runner", type=Path, help="opt into tracked snapshots with an external trusted iOS helper")
    parser.add_argument("--check", choices=sorted(focus.COMMANDS.keys() - MANUAL), help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.check:
        try:
            focus.run(args.check)
        except (OSError, ValueError) as error:
            # Missing tools or an invalid receipt give no test verdict.
            print(error, file=sys.stderr)
            return 2
        return 0
    if args.status and (args.base or args.path or args.ios_runner):
        parser.error("--status reads the existing watcher only")
    if args.watch and args.path:
        parser.error("Use --base for watch mode")
    if args.ios_runner and (os.getenv("CI") or os.getenv("GITHUB_ACTIONS")):
        parser.error("External iOS helpers are only for trusted local development")
    if args.ios_runner and (not args.ios_runner.is_absolute() or not args.ios_runner.is_file()
                            or args.ios_runner.resolve().is_relative_to(ROOT)):
        parser.error("Expected an absolute path to an installed iOS helper outside the checkout")
    return verify(args)


if __name__ == "__main__":
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
