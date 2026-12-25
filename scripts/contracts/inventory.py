#!/usr/bin/env python3
"""Reconcile Rust operations, platform adapters and browser-only entry points.

No Cargo, package manager or network. --write updates the checked-in index.
A handler reference is evidence of reachability, not proof of conformance.
"""
import argparse
from collections import defaultdict
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from clients import APP, ROOT, camel, catalog
from wire import load

RUST = ROOT / "crates/commands/src"
WEB = APP / "web/ui/contracts"
FILE_KEYS = {"make_needing", "set_offline", "set_clock_offset", "set_rules_version", "try_open_bundle"}
INDEX = RUST.parent / "operations.json"


def source(path, generated):
    # Validate the first generation of an operation against its new
    # adapters. Ordinary checks always scan the files actually on disk.
    return generated[path] if generated and path in generated else path.read_text()


def browser(generated=None):
    owners = {}
    for path in sorted(WEB.glob("*.ts")):
        for table in re.findall(r"export const \w+Operations = \{(.*?)\n}", source(path, generated), re.S):
            for key in re.findall(r"^  (\w+): ", table, re.M):
                if key in owners:
                    raise ValueError(f"Duplicate browser operation {key}")
                owners[key] = path.stem
    # Only these transport names differ from the public client keys.
    owners["apply_edits"] = "edits"
    owners["open"] = "../core"
    return owners


def check_names(native, extra, web):
    collisions = set(native) & set(extra)
    delta = (set(web) - set(native)) ^ set(extra)
    if collisions or delta:
        raise ValueError(f"Unclassified or conflicting browser operations {sorted(collisions | delta)}")


def adapters(files, pattern, relative, generated=None):
    names = defaultdict(set)
    for path in files:
        if path.name.endswith("Tests.swift") or "Preview" in path.name:
            continue
        for name in re.findall(pattern, source(path, generated)):
            names[name].add(str(path.relative_to(relative).with_suffix("")))
    return {k: sorted(paths) for k, paths in names.items()}


def handlers(entries):
    owners = defaultdict(set)
    typed = {row["signature"]["input"]: name for name, row in entries.items() if "signature" in row}
    for base in [RUST, ROOT / "crates/ffi/src"]:
        for path in base.glob("*.rs"):
            if path.stem in {"tests", "catalog", "lib", "error", "args", "apps", "family_screen", "policy"}:
                continue
            if path.stem not in {"commands", "ask", "copies", "hub", "voice"} and base != RUST:
                continue
            source = path.read_text().split("#[cfg(test)]\nmod tests")[0]
            for item in re.findall(r'"(\w+)"\s*(?==>|\|)', source):
                owners[item].add(f"{base.parent.name}/{path.stem}")
            for request in re.findall(r"\b(\w+)::NAME\s*=>", source):
                owners[typed[request]].add(f"{base.parent.name}/{path.stem}")
    return {k: sorted(v) for k, v in owners.items()}


def browser_owner(key):
    if key in {"example_event", "save_example_event"}:
        return "ui/calendarSource"
    if key == "apply_edits":
        return "web/edits"
    if key in {"removed_index", "removed_page", "forget_removed"}:
        return "web/session"
    if key.startswith("ask_"):
        return "web/ask"
    if key.startswith("hub_"):
        return "web/hub"
    if key.startswith("near_"):
        return "web/nearby"
    if "invite_demo" in key:
        return "web/invitations"
    if key.startswith(("load_", "recovery_", "backup_")) or key in {
        "new_recovery_demo", "export_backup_demo", "preview_backup_demo"
    }:
        return "web/recovery"
    return "web/lib"


def operations(generated=None, manifest=None):
    doc = load() if manifest is None else manifest
    entries = doc["operations"]
    ops = catalog(doc)
    native = {op.name for op in ops}
    web = browser(generated)
    extra = {name: {k: row[k] for k in ("app", "effect", "access")}
             for name, row in entries.items() if row["route"] == "Browser"}
    check_names(native, extra, web)
    kt = APP / "android/app/src/main/java/org/homefellow/app"
    swift = APP / "ios/Core"
    apple = adapters(swift.rglob("*.swift"), r"\bCommand\(\s*\.(\w+)", swift, generated)
    # The generated decoder mentions every opcode, including unused ones.
    calls = (p for p in kt.rglob("*.kt") if p != kt / "core/WireModels.kt")
    android = adapters(calls, r"\bCoreOperation\.(\w+)", kt, generated)
    owners = handlers(entries)
    rows = {}
    for op in ops:
        key = op.name
        name = camel(key)
        swift_calls = apple.get(name, [])
        kotlin_calls = android.get(name[0].upper() + name[1:], [])
        clients = {}
        if swift_calls:
            clients["apple"] = swift_calls
        if kotlin_calls:
            clients["android"] = kotlin_calls
        if key in web:
            clients["browser"] = web[key]
        if key in FILE_KEYS and clients:
            raise ValueError(f"Test command {key} used by shipping adapters")
        if key not in owners:
            raise ValueError(f"No native handler for {key}")
        row = dict(owner=owners[key], clients=clients, route=op.kind, effect=op.effect, app=op.app,
                   access=op.access, scope=("file-keys" if key in FILE_KEYS else
                                          "shipping" if clients else "legacy-cli"))
        if op.reply:
            row.update(fields=dict(op.fields), flat=op.flat, reply=op.reply, delivery=op.delivery,
                       browserRetry=op.browser_retry)
        rows[key] = row
    for key, policy in extra.items():
        rows[key] = dict(**policy, clients={"browser": web[key]}, scope="browser",
                         owner=[browser_owner(key)],
                         browserRetry=key == "apply_edits")
    return rows


def render(rows):
    # One operation per line. Changes to an adapter are reviewable in isolation.
    lines = [f'    "{key}": {json.dumps(row, sort_keys=True)}' for key, row in sorted(rows.items())]
    return '{\n  "version": 1,\n  "operations": {\n' + ",\n".join(lines) + "\n  }\n}\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    rows = operations()
    output = render(rows)
    if args.write:
        INDEX.write_text(output)
    elif not INDEX.is_file() or INDEX.read_text() != output:
        sys.exit("Stale command inventory. Run python3 scripts/contracts/inventory.py --write")
    for key in ("apple", "android", "browser"):
        print(f"{key}: {sum(key in row['clients'] for row in rows.values())} adapter entries")
    print(f"{sum('fields' in row for row in rows.values())} Rust request signatures")


if __name__ == "__main__":
    main()
