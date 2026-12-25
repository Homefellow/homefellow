"""Generate the English Lists labels from whole phrases, including the count."""
import argparse
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
SOURCE = "assets/design/lists.en.json"
HEADER = f"// Generated from {SOURCE} by scripts/contracts/terms.py --write."
PATHS = {
    "swift": "apps/apple/Sources/Values/ListTerms.swift",
    "kotlin": "apps/android/app/src/main/java/org/homefellow/app/family/ListTerms.kt",
    "web": "apps/web/ui/listTerms.ts",
}


def variants(key, forms):
    if (not re.fullmatch(r"[a-z][A-Za-z0-9]*", key) or not isinstance(forms, dict)
            or "other" not in forms or set(forms) - {"zero", "one", "other"}):
        raise ValueError(f"Invalid Lists label {key}")
    for kind, number in (("zero", 0), ("one", 1), ("other", None)):
        if kind not in forms:
            continue
        phrase = forms[kind]
        if not isinstance(phrase, str):
            raise ValueError(f"Invalid count phrase {key}.{kind}")
        fixed = phrase.replace("{count}", "")
        if (not phrase.isprintable() or not phrase.strip() or phrase.count("{count}") != (0 if kind == "zero" else 1)
                or re.search(r"""[{}\\$"'`\r\n]""", fixed)):
            raise ValueError(f"Invalid count phrase {key}.{kind}")
        yield number, phrase


def emit(language, terms):
    start, end, signature, insert, quote = {
        "swift": ("enum ListTerms {", "}", "static func %s(_ count: Int) -> String", r"\(count)", '"'),
        "kotlin": ("internal object ListTerms {", "}", "fun %s(count: Int): String", "$" + "{count}", '"'),
        "web": ("", "", "export function %s(count: number): string", "$" + "{count}", "`"),
    }[language]
    indent = "    " if start else ""
    lines = [HEADER]
    if language == "kotlin":
        lines.extend(["package org.homefellow.app.family", ""])
    if start:
        lines.append(start)
    for key, forms in terms.items():
        lines.append(indent + signature % key + " {")
        for number, text in variants(key, forms):
            value = quote + text.replace("{count}", insert) + quote
            if language == "web" and "{count}" not in text:
                value = "'" + text + "'"
            clause = f"return {value}"
            if number is not None:
                clause = {
                    "swift": f"if count == {number} {{ {clause} }}",
                    "kotlin": f"if (count == {number}) {clause}",
                    "web": f"if (count === {number}) {clause}",
                }[language]
            lines.append((indent * 2 if start else "  ") + clause)
        lines.append(indent + "}")
    if end:
        lines.append(end)
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    terms = json.loads((ROOT / SOURCE).read_text())
    stale = []
    for language, path in PATHS.items():
        data = emit(language, terms)
        file = ROOT / path
        if args.write:
            file.write_text(data)
        elif not file.is_file() or file.read_bytes() != data.encode():
            stale.append(path)
    for path in stale:
        print(f"Stale {path}. Run python3 scripts/contracts/terms.py --write", file=sys.stderr)
    return bool(stale)


if __name__ == "__main__":
    sys.exit(main())
