"""Offline structural checks for tracked files and a proposed Git history.

Report categories and object ids, never matching text, private patterns or
historical filenames. A clean scan does not establish rights to distribute.
"""
import argparse
import collections
import json
import os
import re
import subprocess
import sys
from pathlib import Path, PurePosixPath

GLOBAL_FORBIDDEN: list[tuple[str, re.Pattern[str]]] = [
    ("Bonjour entitlement", re.compile(r"NSBonjour" r"Services")),
    ("PEM private key block", re.compile(r"^-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----", re.MULTILINE)),
    ("GitHub / API token", re.compile(r"\b(?:ghp_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{20,}|AKIA[0-9A-Z]{16})\b")),
]

# Reject unexpected Tailscale / CGNAT IPs (100.64.0.0/10) outside RFC 6598 placeholder 100.64.0.x
# and explicit CGNAT boundary unit tests.
CGNAT = re.compile(r"\b100\.(?:6[4-9]|[7-9]\d|1[01]\d|12[0-7])\.\d{1,3}\.\d{1,3}\b")
PLACEHOLDER = re.compile(r"^100\.64\.0\.\d{1,3}$")
BOUNDARY_FIXTURES = {"crates/core/src/ask/tests.rs"}

SENSITIVE = (".jks", ".keystore", ".p12", ".p8", ".pem", ".key", ".mobileprovision", ".cer")
OUTPUT = (".apk", ".aab", ".ipa", ".dmg", ".gguf", ".pyc", ".xcarchive", ".so", ".dylib")
PRIVATE_DIRS = {".homefellow", "bench-private", "train-private", ".wrangler", "node_modules", ".gradle"}


def path_problem(path):
    value = PurePosixPath(path.lower())
    name = value.name
    if (name.endswith(SENSITIVE) or name.endswith(".dev.vars")
            or name in (".env", "immich_api_key", "local.properties", "local.xcconfig",
                        "wrangler.local.override.toml")
            or name.startswith((".env.", ".dev.vars."))):
        return "credential or private configuration"
    if name.endswith(OUTPUT) or PRIVATE_DIRS.intersection(value.parts):
        return "private data or build output"
    if name.endswith((".sqlite", ".hfbackup", ".db")) and "fixtures" not in value.parts:
        return "unclassified device storage"
    return None


def denylist():
    path = Path(os.environ.get("HOMEFELLOW_LEAK_PATTERNS")
                or Path.home() / ".config/homefellow/leak-patterns.txt")
    patterns = []
    if path.is_file():
        for index, line in enumerate(path.read_text().splitlines(), 1):
            entry = line.strip()
            if not entry or entry.startswith("#"):
                continue
            try:
                rule = entry[6:] if entry.startswith("regex:") else re.escape(entry)
                patterns.append((f"local denylist pattern #{index}", re.compile(rule)))
            except re.error:
                raise SystemExit(f"Invalid local denylist pattern #{index}") from None
    return patterns


def problems(paths, data, local):
    for path in paths:
        if problem := path_problem(path):
            yield problem
    if b"\0" in data:
        return
    text = data.decode("utf-8", errors="replace")
    for reason, rx in GLOBAL_FORBIDDEN + local:
        if rx.search(text):
            yield reason
    if not set(paths).issubset(BOUNDARY_FIXTURES):
        if any(not PLACEHOLDER.match(ip) for ip in CGNAT.findall(text)):
            yield "non-placeholder CGNAT address"


def git(*args):
    return subprocess.check_output(["git", *args])


def tracked(local):
    invalid = False
    for raw in git("ls-files", "-z").split(b"\0"):
        if not raw:
            continue
        name = os.fsdecode(raw)
        path = Path(name)
        if path.is_symlink():
            data = os.fsencode(os.readlink(path))
        elif path.is_file():
            data = path.read_bytes()
        else:
            continue  # Locally deleted input.
        for reason in problems([name], data, local):
            print(f"public-repo leak guard: {name!r} contains {reason}", file=sys.stderr)
            invalid = True
    return invalid


def history_objects(commit):
    # A blob can move from a harmless location into a private one. Keep every
    # destination, including changes on side branches of merges. NUL-delimited
    # names are opaque, even when they contain line breaks or look like metadata.
    fields = iter(git("log", "--format=%H", "-m", "--raw", "--root", "--no-renames",
                      "--no-abbrev", "-z", commit, "--").split(b"\0"))
    objects = collections.defaultdict(set)
    for raw in fields:
        header = raw.lstrip(b"\n")
        if not header:
            continue
        if header.startswith(b":"):
            _, mode, _, oid, action = header.split()
            name = os.fsdecode(next(fields))
            if mode == b"160000":
                raise SystemExit("Review submodule content separately")
            if action != b"D":
                objects[oid].add(name)
        else:
            objects[header].add("<commit>")
    return objects


def verify_coverage(commit, objects):
    # Cross-check raw deltas against a separate graph traversal. Missing blobs
    # in a partial clone must never turn into an all-clear.
    names = git("rev-list", "--objects", "--no-object-names", commit)
    records = subprocess.check_output(["git", "cat-file", "--batch-check"], input=names)
    expected = set()
    for line in records.splitlines():
        fields = line.split()
        if len(fields) != 3 or fields[1] not in (b"blob", b"commit", b"tree"):
            raise SystemExit("Missing export object")
        if fields[1] != b"tree":
            expected.add(fields[0])
    if not expected or expected != set(objects):
        raise SystemExit("Incomplete history coverage")


def history(revision, local):
    if git("rev-parse", "--is-shallow-repository").strip() != b"false":
        raise SystemExit("Full history required for an export review")
    commit = git("rev-parse", "--verify", "--end-of-options", revision + "^{commit}").strip().decode()
    objects = history_objects(commit)
    verify_coverage(commit, objects)
    counts = collections.Counter()
    findings = collections.defaultdict(list)
    with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as reader:
        for oid, paths in objects.items():
            reader.stdin.write(oid + b"\n")
            reader.stdin.flush()
            actual, kind, length = reader.stdout.readline().split()
            data = reader.stdout.read(int(length))
            if (actual != oid or kind not in (b"blob", b"commit") or len(data) != int(length)
                    or reader.stdout.read(1) != b"\n"):
                raise SystemExit("Incomplete export input")
            counts[kind.decode()] += 1
            if b"\0" in data:
                counts["binary"] += 1
            for reason in sorted(set(problems(paths, data, local))):
                findings[reason].append(oid.decode())
        reader.stdin.close()
        if reader.wait():
            raise SystemExit("Incomplete history walk")
    print(json.dumps(dict(revision=commit, counts=counts, findings=findings), sort_keys=True))
    return bool(findings)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--history", metavar="COMMIT", help="Review all reachable commit and file versions")
    args = parser.parse_args()
    os.environ.update(GIT_NO_REPLACE_OBJECTS="1", GIT_NO_LAZY_FETCH="1")
    restrictions = denylist()
    sys.exit(history(args.history, restrictions) if args.history else tracked(restrictions))
