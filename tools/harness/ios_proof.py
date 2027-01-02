"""Run a single, self-contained XCTest in two private simulator builds."""
from contextlib import contextmanager
import hashlib
from io import BytesIO
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time

import apple_tests


class ProofError(Exception):
    """A fixed reason that is safe to display without paths or child output."""


def git(*args, data=None):
    return subprocess.check_output(["git", *args], input=data, stderr=subprocess.DEVNULL,
                                   env=dict(os.environ, GIT_NO_LAZY_FETCH="1", GIT_NO_REPLACE_OBJECTS="1"))


def revision(ref):
    try:
        return git("rev-parse", "--verify", "--end-of-options", ref + "^{commit}").decode().strip()
    except subprocess.CalledProcessError:
        raise ProofError("unknown-revision") from None


def tree(commit):
    files = {}
    for entry in git("ls-tree", "-rz", commit).split(b"\0")[:-1]:
        header, name = entry.split(b"\t", 1)
        mode, kind, blob = header.split()
        path = Path(name.decode())
        if (mode not in (b"100644", b"100755") or kind != b"blob" or path.is_absolute()
                or ".." in path.parts or ".git" in path.parts):
            raise ProofError("unsafe-tree")
        files[path] = (mode, blob)
    return files


def overlay(test, sources, base, candidate):
    """Only Swift inputs of the selected test target may cross from candidate to base."""
    if not re.fullmatch(r"Homefellow(?:UI)?Tests/[A-Za-z_]\w*/test\w+", test, re.ASCII):
        raise ProofError("invalid-selector")
    ui = test.startswith("HomefellowUITests/")
    tests = "apps/ios/UITests" if ui else "apps/ios/Tests"

    def selected(path):
        screen = not ui and path.is_relative_to("apps/ios/Screens") and path.name.endswith("Tests.swift")
        return path.suffix == ".swift" and ".." not in path.parts and (screen or path.is_relative_to(tests))

    for path in sources:
        if path not in candidate or not selected(path):
            raise ProofError("invalid-source")
        # xcresult reports just the basename, so it must identify one file in both builds.
        if any(p != path and p.name == path.name and selected(p) for p in base.keys() | candidate.keys()):
            raise ProofError("ambiguous-source")
        base[path] = candidate[path]


def materialize(root, files, previous=None):
    """Read exact Git blobs without using the index, working files or checkout filters."""
    old = previous or {}
    for removed in old.keys() - files.keys():
        (root / removed).unlink()
    changed = [path for path in files if old.get(path) != files[path]]
    blobs = BytesIO(git("cat-file", "--batch", data=b"".join(files[path][1] + b"\n" for path in changed)))
    for path in changed:
        mode, blob = files[path]
        oid, kind, size = blobs.readline().split()
        contents = blobs.read(int(size))
        if oid != blob or kind != b"blob" or blobs.read(1) != b"\n":
            raise ProofError("invalid-blob")
        dest = root / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        if path in old:
            dest.unlink()
        with dest.open("xb") as out:
            out.write(contents)
        if mode == b"100755":
            dest.chmod(0o755)


def swift_only(base, candidate):
    return all(path.suffix == ".swift" and path.parts[:2] in (("apps", "ios"), ("apps", "apple"))
               for path in base.keys() | candidate.keys() if base.get(path) != candidate.get(path))


@contextmanager
def workspace(warm, *, cache_name="ios-proof"):
    if not warm:
        with tempfile.TemporaryDirectory(prefix="ios-proof-") as tmp:
            yield Path(tmp)
        return

    # A stable source path keeps Rust's path-remapping flags stable. Only Cargo
    # outputs persist. An existing work directory (even after a crash) is busy.
    cache = Path.cwd() / ".homefellow" / cache_name
    if cache.resolve() != cache:
        raise ProofError("unsafe-cache")
    marker = cache / ".proof-cache-v1"
    if not cache.exists():
        cache.mkdir(mode=0o700, parents=True)
        marker.touch(exist_ok=False)
    if (marker.is_symlink() or not marker.is_file() or cache.stat().st_mode & 0o077
            or (cache / "cargo").is_symlink()):
        raise ProofError("unsafe-cache")
    work = cache / "work"
    try:
        work.mkdir()
    except FileExistsError:
        raise ProofError("cache-busy") from None
    try:
        yield work
    finally:
        shutil.rmtree(work)


def classify(test, sources, code, tree, summary, *, source_paths=(), required_assertion=None):
    """Only one execution, with agreement across the exit status and both xcresult views."""
    target, case = test.split("/", 1)
    nodes = []

    def walk(children):
        for node in children:
            nodes.append(node)
            walk(node.get("children", []))

    walk(tree["testNodes"])
    cases = [node for node in nodes if node["nodeType"] == "Test Case"]
    if not cases:
        return "missing-test"
    if len(cases) != 1 or any(n["nodeType"] in ("Repetition", "Test Case Run") for n in nodes):
        return "ambiguous-result"
    actual = cases[0]
    # XCTest omits the trailing () in the URL on some versions of Xcode.
    url = actual["nodeIdentifierURL"].removesuffix("()")
    if (actual["nodeIdentifier"] != case + "()" or not url.endswith("/" + test)
            or any(n["name"] != target for n in nodes if n["nodeType"] in ("Unit test bundle", "UI test bundle"))):
        return "wrong-test"
    result = actual["result"]
    if result in ("Skipped", "Expected Failure"):
        return "skipped" if result == "Skipped" else "expected-failure"
    failed = result == "Failed"
    counts = dict(totalTestCount=1, skippedTests=0, expectedFailures=0,
                  passedTests=int(not failed), failedTests=int(failed))
    if (result not in ("Passed", "Failed") or summary["result"] != result
            or any(type(summary[k]) is not int or summary[k] != v for k, v in counts.items())
            or any(n.get("result", result) != result for n in nodes)):
        return "ambiguous-result"
    if code != (65 if failed else 0):
        return "infrastructure-error"
    messages = [n for n in nodes if n["nodeType"] == "Failure Message"]
    failures = summary["testFailures"]
    if not failed:
        return "passed" if not messages and failures == [] else "ambiguous-result"
    if not messages or not failures:
        return "non-assertion"
    assertions = []
    # A crash, timeout or unrelated diagnostic alongside an assertion invalidates the proof.
    for message in messages:
        if not any(message is child for child in actual.get("children", [])):
            return "non-assertion"
        text = message["name"]
        if "sourceLocation" in message:
            location = message["sourceLocation"]
            path, line = location["filePath"], location["lineNumber"]
            if path not in source_paths or type(line) is not int or line < 1:
                return "wrong-source"
            file = Path(path).name
        else:
            match = re.fullmatch(r"([^/\n]+\.swift):([1-9]\d*): (.*)", text, re.DOTALL)
            if not match:
                return "non-assertion"
            file, number, text = match.groups()
            line = int(number)
        lines = sources.get(file, [])
        named = re.match(r"(XCT(?:Assert\w*|Unwrap|Fail)) failed\b", text)
        if not named and not text.startswith("failed - "):
            return "non-assertion"
        kind = named[1] if named else "XCTFail"
        # Swift's XCTAssert is an alias of XCTAssertTrue.
        call = r"XCTAssert(?:True)?" if kind == "XCTAssertTrue" else kind
        if line > len(lines):
            return "wrong-source"
        if required_assertion is not None and (file, line) != required_assertion:
            return "wrong-assertion"
        source = lines[line - 1]
        if kind == "XCTAssertEqualWithAccuracy" and re.search(r"\bXCTAssertEqual\s*\(.*\baccuracy\s*:", source):
            call = "XCTAssertEqual"
        if not re.search(rf"\b{call}\s*\(", source):
            return "wrong-source"
        assertions.append(text)
    for issue in failures:
        if (issue["targetName"] != target or issue["testIdentifierString"].removesuffix("()") != case
                or issue.get("testIdentifierURL", url).removesuffix("()") != url):
            return "wrong-test"
    # Xcode 27.3 summarizes the first issue per failed case, even when the
    # detailed tree contains multiple source-located assertions for that case.
    reported = [issue["failureText"] for issue in failures]
    first_only = reported == assertions[:1] and all("sourceLocation" in m for m in messages)
    if not first_only and sorted(reported) != sorted(assertions):
        return "non-assertion"
    return "assertion"


def run(root, cargo, args, incremental, leg, *, required_assertion=None):
    app = root / "apps/ios"
    env = {key: os.environ[key] for key in ("PATH", "HOME", "USER", "TMPDIR", "DEVELOPER_DIR",
                                           "CARGO_HOME", "RUSTUP_HOME") if key in os.environ}
    env.update(CARGO_NET_OFFLINE="true", RUSTUP_AUTO_INSTALL="0",
               CARGO_TARGET_DIR=str(cargo), CARGO_BUILD_JOBS=str(args.jobs),
               CARGO_PROFILE_RELEASE_OPT_LEVEL="1")
    project = ["-project", "Homefellow.xcodeproj", "-scheme", "Homefellow", "-configuration", "Debug",
               "-derivedDataPath", "build", "-only-testing:" + args.test]

    def command(*cmd, check=True):
        return subprocess.run(cmd, cwd=app, env=env, check=check, timeout=3600).returncode

    try:
        if not incremental:
            command("sh", "scripts/build-ffi.sh", "aarch64-apple-ios-sim")
        command("xcodegen", "generate", "--quiet")
        command("xcodebuild", "-quiet", "build-for-testing", *project, "-jobs", str(args.jobs),
                f"OTHER_SWIFT_FLAGS=$(inherited) -j{args.jobs}", "-destination", "generic/platform=iOS Simulator",
                "HF_MAILBOX_ADDRESS=", "HF_MODEL_BASE_URL=", "HF_WAKE_RELAY=")
        command("sh", "scripts/check-key-store.sh", "build/Build/Products/Debug-iphonesimulator/Homefellow.app")
    except subprocess.CalledProcessError as error:
        leg["build_step"] = error.cmd[1] if error.cmd[0] == "sh" else error.cmd[0]
        leg["exit"] = error.returncode
        return "build-error"

    with tempfile.TemporaryDirectory() as tmp, apple_tests.simulator(args.profile) as (destination, _, _):
        bundle = Path(tmp) / "Test.xcresult"
        code = command("xcodebuild", "test-without-building", *project, "-destination", destination,
                       "-parallel-testing-enabled", "NO", "-collect-test-diagnostics", "never",
                       "-resultBundlePath", bundle, check=False)
        leg["exit"] = code
        if not bundle.is_dir():
            return "missing-result"

        def read(view):
            return json.loads(subprocess.check_output(
                ["xcrun", "xcresulttool", "get", "test-results", view, "--path", bundle], env=env, timeout=60))

        try:
            sources = {p.name: (root / p).read_text().splitlines() for p in args.source}
            return classify(args.test, sources, code, read("tests"), read("summary"),
                            source_paths={str(root / p) for p in args.source},
                            required_assertion=required_assertion)
        except (ValueError, KeyError, TypeError, AttributeError, subprocess.CalledProcessError):
            return "invalid-result"


def prove(args, report):
    base_id, candidate_id = revision(args.base), revision(args.candidate)
    if base_id == candidate_id:
        raise ProofError("identical-revisions")
    base, candidate = tree(base_id), tree(candidate_id)
    overlay(args.test, args.source, base, candidate)
    if base == candidate:
        raise ProofError("identical-inputs")
    report.update(test=args.test, profile=args.profile, base=dict(commit=base_id), candidate=dict(commit=candidate_id))
    with workspace(args.warm) as work:
        root = work / "base"
        cargo = work.parent / "cargo" if args.warm else work / "cargo"
        materialize(root, base)

        def hashes():
            return {str(p): hashlib.sha256((root / p).read_bytes()).hexdigest() for p in args.source}

        report["sources"] = hashes()
        _, suite, method = args.test.split("/")
        declaration = rf"\b(?:class|extension)\s+{suite}\b.*?\bfunc\s+{method}\s*\("
        if not any(re.search(declaration, (root / p).read_text(), re.DOTALL) for p in args.source):
            raise ProofError("method-not-in-source")
        for program in ("xcodebuild", "xcrun", "xcodegen"):
            if not shutil.which(program):
                raise ProofError("missing-" + program)
        for label in ("base", "candidate"):
            leg = report[label]
            start = time.monotonic()
            incremental = label == "candidate" and swift_only(base, candidate)
            if label == "candidate":
                if not incremental:
                    root = work / "candidate"
                    cargo = work / "candidate-cargo"
                materialize(root, candidate, base if incremental else None)
            leg["result"] = "infrastructure-error"
            leg["result"] = run(root, cargo, args, incremental, leg)
            if hashes() != report["sources"]:
                raise ProofError("source-changed")
            leg["seconds"] = round(time.monotonic() - start, 2)
            if leg["result"] not in ("passed", "assertion"):
                return 2
    return 0 if (report["base"]["result"], report["candidate"]["result"]) == ("assertion", "passed") else 1
