#!/usr/bin/env python3
"""Export client bounds from their Rust owners. Run with --write to update."""
import argparse
from math import prod
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
HEADER = "// Generated from crates/core and crates/protocol by scripts/contracts/limits.py --write."
SOURCES = {
    "protocol/src/canonical.rs": ["MAX_SAFE_INTEGER"],
    "core/src/device/mod.rs": ["AUTOMATIC_BACKUP_HOURS"],
    "core/src/contacts_csv.rs": ["MAX_CSV_BYTES"],
    "core/src/photos.rs": ["MAX_PICKS_PER_COLLECTION", "PHOTO_PICK_MAX_BYTES"],
    "core/src/ask/chat.rs": ["MAX_QUESTION"],
    "core/src/device/hub.rs": [
        "MAX_HUB_ASK_HISTORY", "MAX_HUB_ASK_TURN_CHARS",
        "DEFAULT_HUB_PHOTO_SEARCH_LIMIT", "MAX_HUB_PHOTO_SEARCH_LIMIT",
        "MAX_HUB_PHOTO_SEARCH_PEOPLE", "MAX_HUB_PHOTO_SEARCH_QUERY", "MAX_HUB_PHOTO_SEARCH_PAGE",
    ],
}


def bounds():
    for file, names in SOURCES.items():
        source = (ROOT / "crates" / file).read_text()
        for name in names:
            # These Rust definitions use plain integers or a product of
            # integers. Stop on any change that needs a different reader.
            values = re.findall(rf"^pub const {name}: (?:u32|usize|i64) = (.+);$", source, re.M)
            if len(values) != 1 or not re.fullmatch(r"[0-9_]+(?: \* [0-9_]+)*", values[0]):
                raise ValueError(f"Expected one numeric {name} in {file}")
            value = prod(int(part) for part in values[0].split(" * "))
            limit = 2**53 - 1 if name == "MAX_SAFE_INTEGER" else 2**31 - 1
            if not 0 < value <= limit:
                raise ValueError(f"{name} does not fit its client type")
            first, *tail = name.lower().split("_")
            yield name, first + "".join(word.title() for word in tail), value


def files():
    swift = [HEADER, "", "enum ClientLimits {"]
    kotlin = [HEADER, "package org.homefellow.app.core", "", "internal object ClientLimits {"]
    web = [HEADER, ""]
    for name, short, value in bounds():
        swift.append(f"    static let {short} = {value:_}")
        suffix = "L" if name == "MAX_SAFE_INTEGER" else ""
        kotlin.append(f"    const val {name} = {value:_}{suffix}")
        web.append(f"export const {short} = {value:_}")
    android = "apps/android/app/src/main/java/org/homefellow/app/core"
    yield "apps/ios/Core/ClientLimits.swift", swift + ["}"]
    yield android + "/ClientLimits.kt", kotlin + ["}"]
    yield "apps/web/ui/contracts/limits.ts", web


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    stale = False
    for path, lines in files():
        file = ROOT / path
        content = "\n".join(lines) + "\n"
        if args.write:
            file.write_text(content)
        elif not file.is_file() or file.read_bytes() != content.encode():
            print(f"Stale {path}. Run python3 scripts/contracts/limits.py --write", file=sys.stderr)
            stale = True
    return int(stale)


if __name__ == "__main__":
    sys.exit(main())
