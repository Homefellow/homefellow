#!/usr/bin/env python3
"""Check the offline command manifest against both Rust inputs and the client generator."""
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from clients import ENVELOPE_READERS, ROOT, catalog

BASE = ROOT / "crates/commands"
FIXTURE = ROOT / "crates/ffi/tests/fixtures/maintenance.json"
REBUILD = "cargo run --locked --offline -p homefellow-commands --example contract -- --write"
MODES = {"Required", "Nullable", "Optional", "Replace", "Default", "Legacy", "Maybe"}
SCALARS = {"Text", "Flag", "RowId", "EntryId", "Revision", "Natural", "PartialDate", "Day",
           "Length", "DistanceUnit", "DeliveryId", "Uint", "Digest", "Gap", "BackupBytes", "Yes", "Positive",
           "No", "Number", "NullValue", "Diagnostic", "Integer", "Hour", "Minute", "Moment", "Wall", "Nonempty",
           "EmptyList", "LookupResult", "Matrix", "Jpeg", "BrowserActions"}


def digest():
    result = hashlib.sha256()
    for path in ("src/catalog.rs", "src/policy.rs", "src/error.rs", "examples/contract/schema.rs",
                 "src/backup.rs", "../core/src/device/copies/backup/coverage.rs",
                 "examples/contract/boundary/mod.rs", "examples/contract/boundary/identity.rs",
                 "examples/contract/boundary/ask.rs",
                 "examples/contract/boundary/edits.rs",
                 "examples/contract/boundary/family.rs",
                 "examples/contract/boundary/collections.rs",
                 "examples/contract/boundary/calendar.rs",
                 "examples/contract/boundary/views.rs",
                 "examples/contract/boundary/auxiliary.rs",
                 "examples/contract/boundary/browser.rs",
                 "examples/contract/boundary/web_actions.rs"):
        result.update((BASE / path).read_bytes())
        result.update(b"\0")
    return result.hexdigest()


def unique(pairs):
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("Duplicate field in command manifest")
    return fields


def load():
    return json.loads((BASE / "contract.json").read_text(), object_pairs_hook=unique)


def verify(doc, inventory=None):
    if doc["version"] != 1 or doc["inputs"] != digest():
        raise ValueError(f"Stale compiler output. Run {REBUILD}")
    ops = doc["operations"]
    if inventory is None:
        inventory = json.loads((BASE / "operations.json").read_text())["operations"]
    if set(ops) != set(inventory):
        raise ValueError("Stale operation inventory. Run python3 scripts/contracts/clients.py --write")
    native = {op.name: op for op in catalog(doc)}
    for key, row in ops.items():
        saved = inventory[key]
        if row["route"] != saved.get("route", "Browser") or any(
                row[k] != saved[k] for k in ("access", "app", "effect")):
            raise ValueError(f"Wrong policy for {key}")
        if row["route"] == "LocalWrite" and row["effect"] == "Household":
            raise ValueError(f"Household change reported as local for {key}")
        if key not in native:
            if "signature" in row:
                raise ValueError(f"Unexpected browser signature for {key}")
            continue
        op = native[key]
        if (saved.get("reply", "") != op.reply or saved.get("fields", {}) != dict(op.fields) or
                saved.get("delivery", "") != op.delivery or saved.get("flat", False) != op.flat or
                saved.get("browserRetry", False) != op.browser_retry):
            raise ValueError(f"Rust signature differs for {key}")
    records = doc["records"]
    variants = doc["variants"]
    for name, parent in doc["bases"].items():
        if (name not in records or parent not in records or not records[parent] or
                any(records[name].get(key) != spec for key, spec in records[parent].items())):
            raise ValueError(f"Broken record extension {name}")
        ancestors = {name}
        while parent in doc["bases"]:
            if parent in ancestors:
                raise ValueError(f"Circular record extension {name}")
            ancestors.add(parent)
            parent = doc["bases"][parent]
    for name, rule in doc["alternatives"].items():
        keys = rule["keys"]
        if (type(rule["reset"]) is not bool or len(keys) < 2 or len(set(keys)) != len(keys) or
                any(records.get(name, {}).get(k, {}).get("presence")
                    not in {"Maybe", "Optional", "Legacy", "Replace"} for k in keys)):
            raise ValueError(f"Invalid alternatives for {name}")
    choices = doc["choices"]
    for name, choice in choices.items():
        if (name in variants or name in records or name in SCALARS or not choice["tag"] or not choice["cases"] or
                any(arm not in records or choice["tag"] in records[arm] for arm in choice["cases"].values())):
            raise ValueError(f"Invalid tagged choice {name}")
    if variants.keys() & (records.keys() | SCALARS) or any(
        not choices or len(choices) != len(set(choices)) or not all(isinstance(v, str) for v in choices)
        for choices in variants.values()
    ):
        raise ValueError("Ambiguous variant")
    aliases = doc["aliases"]
    defined = records.keys() | variants.keys() | choices.keys() | SCALARS
    for key, spec in aliases.items():
        args = spec["members"]
        if (key in defined or not args or not set(args) <= defined | aliases.keys() or
                spec["form"] not in {"Either", "Dictionary", "Projection", "Array", "Exact", "TaggedOrLegacy"} or
                (len(args) == 1) == (spec["form"] in {"Either", "TaggedOrLegacy"}) or
                (spec["form"] == "TaggedOrLegacy" and (len(args) != 2 or args[0] not in choices or args[1] not in records)) or
                (spec["form"] in {"Projection", "Exact"} and args[0] not in records)):
            raise ValueError(f"Invalid composition for {key}")
    def check_cycle(key, path):
        if key in path:
            raise ValueError(f"Recursive wire alias {key}")
        for member in aliases.get(key, {}).get("members", []):
            check_cycle(member, path | {key})
    for key in aliases:
        check_cycle(key, set())

    kinds = defined | aliases.keys()
    for record, fields in records.items():
        for key, field in fields.items():
            if (field["type"] not in kinds or field["presence"] not in MODES
                    or type(field["list"]) is not bool):
                raise ValueError(f"Unsupported type in {record}.{key}")
            if record == "BackupCoverage":
                checks = {"Flag": {"Yes", "No", "Info"}, "Uint": {"Info"},
                          "Natural": {"Zero", "Info"}, "Gap": {"Empty"}}
                if field.get("automatic") not in checks.get(field["type"], set()) or field["list"] != (field["type"] == "Gap"):
                    raise ValueError(f"Unsupported coverage test for {key}")
    for key, op in ops.items():
        boundary = op.get("boundary")
        if adapter := op.get("browser"):
            if ("browser" not in inventory[key]["clients"] or op["route"] == "Browser" or
                    adapter["request"] not in records or adapter["success"] not in records):
                raise ValueError(f"Invalid web override for {key}")
        if op["scope"] != inventory[key]["scope"]:
            raise ValueError(f"Incorrect caller scope for {key}")
        if not boundary:
            raise ValueError(f"Missing boundary for {key}")
        if boundary.get("owner") not in inventory[key]["owner"]:
            raise ValueError(f"Missing handler for {key}")
        if (boundary["request"] not in records.keys() | choices.keys() or
                boundary["success"] not in records.keys() | choices.keys() | aliases.keys() or
                boundary["refusal"] != "Failure" or not set(boundary["expected"]) <= set(doc["refusals"]) or
                not set(boundary["invalidate"]) <= ops.keys()):
            raise ValueError(f"Incomplete contract for {key}")
        sig = op.get("signature")
        if sig:
            flat = [kind for kind, reader in sig["fields"].values() if reader in ENVELOPE_READERS]
            request = boundary["request"]
            if (sig["reply"] != boundary["success"] or
                    (flat and (flat != [request] or len(sig["fields"]) != 1)) or
                    (not flat and (request != sig["input"] or set(sig["fields"]) != set(records[request])))):
                raise ValueError(f"Wire shape differs from the declared Rust members for {key}")
    if len(set(doc["refusals"])) != len(doc["refusals"]):
        raise ValueError("Duplicate refusal code")


if __name__ == "__main__":
    spec = load()
    verify(spec)
    print(f"Verified {len(spec['operations'])} compiled policies and {len(spec['records'])} wire records.")
