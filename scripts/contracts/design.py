"""Generate values. The native palettes still resolve appearance on the device."""
import argparse
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
SOURCE = "assets/design/tokens.json"
ANDROID = "apps/android/app/src/main/java/org/homefellow/app/"
HEADER = f"Generated from {SOURCE} by scripts/contracts/design.py --write."
CSS = {"ink2": "sub", "ink3": "hint", "hairline": "hair", "sunPale": "pale", "error": "danger"}


def rgb(value):
    if not re.fullmatch(r"#[0-9a-fA-F]{6}", value):
        raise ValueError(f"Expected #RRGGBB, got {value!r}")
    return value[1:].upper()


def channels(entry):
    for mode in ("light", "dark"):
        alpha = entry.get(mode + "Opacity", 1)
        if type(alpha) not in (int, float) or not 0 <= alpha <= 1:
            raise ValueError(f"Expected opacity between 0 and 1, got {alpha!r}")
        yield rgb(entry[mode]), alpha


def swift(entry):
    (light, lo), (dark, hi) = channels(entry)
    return f"Tone(light: 0x{light}, dark: 0x{dark}, lightOpacity: {lo}, darkOpacity: {hi})"


def android(entry):
    return ", ".join(f"0x{round(alpha * 255):02X}{value}" for value, alpha in channels(entry))


def styles(tokens):
    light, dynamic = [], []
    for key, entry in tokens["colour"].items():
        name = CSS.get(key, key)
        a, b = (("#" + value + ("" if alpha == 1 else f"{round(alpha * 255):02X}")).lower()
                for value, alpha in channels(entry))
        light.append(f"  --{name}: {a};")
        if a != b:
            dynamic.append(f"  --{name}: light-dark({a}, {b});")
    light.append("  --fixed-ink: " + tokens["colour"]["ink"]["light"].lower() + ";")
    capsule = tokens["person"]["brown"]
    dynamic.append("  --capsule: light-dark(" + capsule["light"].lower() + ", " + capsule["dark"].lower() + ");")
    return "\n".join([f"/* {HEADER} */", ".lab {", *light, *dynamic, "}", ""])


def outputs(tokens):
    colours = tokens["colour"]
    people = tokens["person"]
    fills = [rgb(value) for value in tokens["fills"]]
    if not fills or not colours or not people:
        raise ValueError("A palette must include text, people and fills")
    for name in (*colours, *people):
        if not re.fullmatch(r"[a-z][A-Za-z0-9]*", name):
            raise ValueError(f"Invalid design key {name!r}")
    for name in ("sun", "cream", "night"):
        a, b = channels(colours[name])
        if a != b or a[1] != 1:
            raise ValueError(f"{name} has a fixed opaque use")
    for entry in people.values():
        if any(alpha != 1 for _, alpha in channels(entry)):
            raise ValueError("Person colours must be opaque")
    yield "apps/apple/Sources/Values/DesignTokens.swift", "\n".join([
        f"// {HEADER}",
        "enum DesignTokens {",
        "    struct Tone: Sendable {",
        "        let light, dark: UInt32",
        "        let lightOpacity, darkOpacity: Double",
        "    }",
        *(f"    static let {key} = {swift(value)}" for key, value in colours.items()),
        "    static let fills: [UInt32] = [" + ", ".join("0x" + value for value in fills) + "]",
        "    static let people: [String: Tone] = [",
        *(f'        "{key}": {swift(value)},' for key, value in people.items()),
        "    ]",
        "}", "",
    ])
    yield ANDROID + "design/DesignTokens.kt", "\n".join([
        f"// {HEADER}",
        "package org.homefellow.app.design", "",
        "internal object DesignTokens {",
        "    class Tone(val light: Long, val dark: Long) {",
        "        operator fun invoke(isDark: Boolean) = if (isDark) dark else light",
        "    }",
        *(f"    val {key} = Tone({android(value)})" for key, value in colours.items()),
        "    val fills = listOf(" + ", ".join("0xFF" + value for value in fills) + ")",
        "}", "",
    ])
    yield ANDROID + "screen/PersonColour.kt", "\n".join([
        f"// {HEADER}",
        "package org.homefellow.app.screen", "",
        "enum class PersonColour(val light: Long, val dark: Long) {",
        ",\n".join(f"    {key[0].upper() + key[1:]}({android(value)})" for key, value in people.items()) + ";", "",
        "    companion object {",
        "        fun named(word: String?, n: Int): PersonColour =",
        "            entries.firstOrNull { it.name.equals(word, ignoreCase = true) } ?: entries[n % entries.size]",
        "    }",
        "}", "",
    ])
    yield "apps/web/ui/designTokens.css", styles(tokens)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    tokens = json.loads((ROOT / SOURCE).read_text())
    stale = []
    for path, content in outputs(tokens):
        file = ROOT / path
        if args.write:
            file.write_text(content)
        elif not file.is_file() or file.read_bytes() != content.encode():
            stale.append(path)
    for path in stale:
        print(f"Stale {path}. Run python3 scripts/contracts/design.py --write", file=sys.stderr)
    return bool(stale)


if __name__ == "__main__":
    sys.exit(main())
