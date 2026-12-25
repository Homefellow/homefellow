#!/usr/bin/env python3
"""Check or regenerate the client-facing data from the Rust built-ins."""
import argparse
import dataclasses
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
SOURCE = Path("crates/core/src/apps.rs")
HEADER = f"// Generated from {SOURCE} by scripts/contracts/apps.py --write.\n"


@dataclasses.dataclass(frozen=True)
class App:
    name: str
    key: str
    title: str
    detail: str
    screen: str
    start: str

    @property
    def swift(self):
        return self.name[0].lower() + self.name[1:]


def catalog():
    source = (ROOT / SOURCE).read_text()
    body = source.split("\nbuilt_ins! {\n")[1].split("\n}", 1)[0]
    apps = []
    for line in body.splitlines():
        # Reject escapes or interpolation until all three writers support them.
        row = re.fullmatch(
            r'\s*([A-Z][a-zA-Z0-9]*): "([a-z][a-z0-9_]*)", "([a-zA-Z0-9 ,.\-]+)", '
            r'"([a-zA-Z0-9 ,.\-]+)", (Lists|Chores|Never|Frames), (Always|WithChildren|Off);',
            line,
        )
        if row is None:
            raise ValueError(f"Unrecognized built-in in {SOURCE}: {line}")
        apps.append(App(*row.groups()))
    if not apps or len({a.key for a in apps}) != len(apps):
        raise ValueError(f"Missing or duplicate household app key in {SOURCE}")
    return apps


def swift(apps):
    lines = [HEADER, "enum BuiltInApp: String, Codable, CaseIterable, Sendable {"]
    lines.extend(f'    case {a.swift} = "{a.key}"' for a in apps)
    for field in ("title", "detail"):
        lines += ["", f"    var {field}: String {{", "        switch self {"]
        lines.extend(f'        case .{a.swift}: "{getattr(a, field)}"' for a in apps)
        lines += ["        }", "    }"]
    lines += ["", "    // PreviewRunner has no store. Real starts always use Rust."]
    for children in (False, True):
        choices = [a for a in apps if a.start == "Always" or (children and a.start == "WithChildren")]
        name = "withChildren" if children else "withoutChildren"
        values = ", ".join("." + a.swift for a in choices)
        lines.append(f"    static let {name}: [BuiltInApp] = [{values}]")
    return "\n".join(lines + ["}", ""])


def kotlin(apps):
    lines = [
        HEADER + "package org.homefellow.app.core",
        "",
        "enum class BuiltInApp(val key: String, val title: String, val detail: String) {",
    ]
    lines += [f'    {a.name}("{a.key}", "{a.title}", "{a.detail}"),' for a in apps]
    lines[-1] = lines[-1][:-1] + ";"
    return "\n".join(lines + [
        "",
        "    companion object {",
        "        fun from(key: String?): BuiltInApp? = entries.find { it.key == key }",
        "    }",
        "}",
        "",
    ])


def typescript(apps):
    keys = ", ".join(f"'{a.key}'" for a in apps)
    lines = [
        HEADER + f"export const appKeys = [{keys}] as const",
        "export type BuiltInApp = (typeof appKeys)[number]",
        "export const appInfo = {",
    ]
    lines += [f"  {a.key}: {{ title: '{a.title}', detail: '{a.detail}' }}," for a in apps]
    return "\n".join(lines + [
        "} as const",
        "",
        "export function isBuiltInApp(value: unknown): value is BuiltInApp {",
        "  return typeof value === 'string' && Object.hasOwn(appInfo, value)",
        "}",
        "",
    ])


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--write", action="store_true")
    write = args.parse_args().write
    apps = catalog()
    outputs = {
        "ios/Core/Models/BuiltInApp.swift": swift(apps),
        "android/app/src/main/java/org/homefellow/app/core/BuiltInApp.kt": kotlin(apps),
        "web/ui/builtInApps.ts": typescript(apps),
    }
    stale = []
    for file, contents in outputs.items():
        path = ROOT / "apps" / file
        if write:
            path.write_text(contents)
        elif not path.is_file() or path.read_bytes() != contents.encode():
            stale.append(file)
    if stale:
        print("Stale built-ins. Run python3 scripts/contracts/apps.py --write", file=sys.stderr)
        print(*stale, sep="\n", file=sys.stderr)
        return 1
    print(f"Checked {len(apps)} built-in household apps in Swift, Kotlin and TypeScript.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
