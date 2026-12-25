#!/usr/bin/env python3
"""Generate or update a Sparkle 2 appcast.xml feed for Homefellow macOS direct releases.

Zero external dependencies (Python stdlib only).

Examples:
  python3 scripts/generate-appcast.py --self-test
  python3 scripts/generate-appcast.py \
      --version 1.0.0 --build 202612011200 \
      --dmg-url https://releases.homefellow.org/1.0.0/Homefellow-1.0.0-aarch64.dmg \
      --dmg-path apps/macos/out/release/1.0.0/Homefellow-1.0.0-aarch64.dmg \
      --ed-signature "<sparkle-ed25519-base64-sig>" \
      --notes-file "$RELEASE_NOTES" \
      --out apps/macos/out/release/appcast.xml
"""

from __future__ import annotations

import argparse
import email.utils
import html
import pathlib
import sys
import tempfile
import xml.etree.ElementTree as ET
from datetime import datetime, timezone

SPARKLE_NS = "http://www.andymatuschak.org/xml-namespaces/sparkle"
DC_NS = "http://purl.org/dc/elements/1.1/"

ET.register_namespace("sparkle", SPARKLE_NS)
ET.register_namespace("dc", DC_NS)


def notes_to_html(text: str) -> str:
    lines = [line.strip() for line in text.strip().splitlines() if line.strip()]
    if not lines:
        return "<p>Bug fixes and improvements.</p>"
    parts: list[str] = []
    in_list = False
    for line in lines:
        if line.startswith(("•", "-", "*")):
            if not in_list:
                parts.append("<ul>")
                in_list = True
            item = line.lstrip("•-* ").strip()
            parts.append(f"<li>{html.escape(item)}</li>")
        else:
            if in_list:
                parts.append("</ul>")
                in_list = False
            parts.append(f"<p>{html.escape(line)}</p>")
    if in_list:
        parts.append("</ul>")
    return "\n".join(parts)


def build_appcast(
    *,
    version: str,
    build: str,
    dmg_url: str,
    length: int,
    ed_signature: str,
    min_macos: str = "15.0",
    notes_text: str = "",
    existing_xml: str | None = None,
    pub_date: str | None = None,
) -> str:
    if not dmg_url.startswith("https://"):
        raise ValueError(f"dmg_url must be https:// (got {dmg_url!r})")
    if length <= 0:
        raise ValueError(f"length must be positive (got {length})")
    if not ed_signature.strip():
        raise ValueError("ed_signature must be non-empty (from Sparkle sign_update)")

    pub = pub_date or email.utils.format_datetime(datetime.now(timezone.utc))

    if existing_xml:
        root = ET.fromstring(existing_xml)
        channel = root.find("channel")
        if channel is None:
            raise ValueError("existing appcast.xml is missing <channel>")
    else:
        root = ET.Element("rss", {"version": "2.0"})
        channel = ET.SubElement(root, "channel")
        ET.SubElement(channel, "title").text = "Homefellow for macOS"
        ET.SubElement(channel, "link").text = "https://homefellow.org/"
        ET.SubElement(channel, "description").text = "Updates for Homefellow on macOS."
        ET.SubElement(channel, "language").text = "en"

    # Replace any existing item with the exact same sparkle:version (idempotent reruns).
    for old in list(channel.findall("item")):
        v_el = old.find(f"{{{SPARKLE_NS}}}version")
        if v_el is not None and (v_el.text or "").strip() == build:
            channel.remove(old)

    item = ET.Element("item")
    ET.SubElement(item, "title").text = f"Homefellow {version}"
    ET.SubElement(item, "pubDate").text = pub
    ET.SubElement(item, f"{{{SPARKLE_NS}}}version").text = build
    ET.SubElement(item, f"{{{SPARKLE_NS}}}shortVersionString").text = version
    ET.SubElement(item, f"{{{SPARKLE_NS}}}minimumSystemVersion").text = min_macos
    ET.SubElement(item, "description").text = notes_to_html(notes_text)
    ET.SubElement(
        item,
        "enclosure",
        {
            "url": dmg_url,
            "length": str(length),
            "type": "application/octet-stream",
            f"{{{SPARKLE_NS}}}edSignature": ed_signature.strip(),
        },
    )

    # Insert newest release right after channel header metadata.
    insert_at = 0
    for idx, child in enumerate(list(channel)):
        if child.tag in ("title", "link", "description", "language"):
            insert_at = idx + 1
    channel.insert(insert_at, item)

    ET.indent(root, space="  ")
    return '<?xml version="1.0" encoding="utf-8"?>\n' + ET.tostring(root, encoding="unicode") + "\n"


def self_test() -> None:
    xml_v1 = build_appcast(
        version="1.0.0",
        build="202612011200",
        dmg_url="https://releases.homefellow.org/1.0.0/Homefellow-1.0.0-aarch64.dmg",
        length=42_000_000,
        ed_signature="TEST_SIG_V1==",
        notes_text="Welcome to Homefellow 1.0!\n• Shared calendar\n• On-device Ask AI",
        pub_date="Tue, 01 Dec 2026 12:00:00 +0000",
    )
    xml_v2 = build_appcast(
        version="1.0.1",
        build="202612151200",
        dmg_url="https://releases.homefellow.org/1.0.1/Homefellow-1.0.1-aarch64.dmg",
        length=42_100_000,
        ed_signature="TEST_SIG_V2==",
        notes_text="Bug fixes.",
        existing_xml=xml_v1,
        pub_date="Tue, 15 Dec 2026 12:00:00 +0000",
    )
    root = ET.fromstring(xml_v2)
    items = root.findall("./channel/item")
    assert len(items) == 2, f"expected 2 items, got {len(items)}"
    assert items[0].find(f"{{{SPARKLE_NS}}}shortVersionString").text == "1.0.1"
    assert items[1].find(f"{{{SPARKLE_NS}}}shortVersionString").text == "1.0.0"
    enc = items[0].find("enclosure")
    assert enc is not None and enc.attrib[f"{{{SPARKLE_NS}}}edSignature"] == "TEST_SIG_V2=="
    # Verify idempotent replacement of same build number
    xml_v2_again = build_appcast(
        version="1.0.1",
        build="202612151200",
        dmg_url="https://releases.homefellow.org/1.0.1/Homefellow-1.0.1-aarch64.dmg",
        length=42_200_000,
        ed_signature="TEST_SIG_V2_NEW==",
        existing_xml=xml_v2,
    )
    items2 = ET.fromstring(xml_v2_again).findall("./channel/item")
    assert len(items2) == 2, "expected idempotent update of existing build"
    assert items2[0].find("enclosure").attrib["length"] == "42200000"
    # Verify non-HTTPS rejection
    try:
        build_appcast(
            version="1.0.0",
            build="1",
            dmg_url="http://example.com/a.dmg",
            length=10,
            ed_signature="SIG",
        )
        raise AssertionError("expected http:// URL to be rejected")
    except ValueError:
        pass
    with tempfile.TemporaryDirectory() as td:
        p = pathlib.Path(td) / "appcast.xml"
        p.write_text(xml_v2_again, encoding="utf-8")
        assert ET.fromstring(p.read_text(encoding="utf-8")).tag == "rss"
    print("OK: scripts/generate-appcast.py --self-test passed")


def main() -> None:
    parser = argparse.ArgumentParser(description="Generate Sparkle 2 appcast.xml for macOS.")
    parser.add_argument("--self-test", action="store_true", help="Run built-in verification tests")
    parser.add_argument("--version", help="Short version string (e.g. 1.0.0)")
    parser.add_argument("--build", help="Numeric bundle build version (CFBundleVersion)")
    parser.add_argument("--dmg-url", help="Public https:// URL to the notarized DMG")
    parser.add_argument("--dmg-path", type=pathlib.Path, help="Local DMG path to measure byte length")
    parser.add_argument("--length", type=int, help="DMG byte length (if --dmg-path is omitted)")
    parser.add_argument("--ed-signature", help="Base64 Sparkle EdDSA signature from sign_update")
    parser.add_argument("--min-macos", default="15.0", help="Minimum macOS version (default: 15.0)")
    parser.add_argument("--notes-file", type=pathlib.Path, help="Plain-text release notes file")
    parser.add_argument("--existing", type=pathlib.Path, help="Existing appcast.xml to preserve older items")
    parser.add_argument("--out", type=pathlib.Path, help="Output path (defaults to stdout)")
    args = parser.parse_args()

    if args.self_test:
        self_test()
        return

    for req in ("version", "build", "dmg_url", "ed_signature"):
        if not getattr(args, req):
            parser.error(f"--{req.replace('_', '-')} is required")

    if args.dmg_path:
        length = args.dmg_path.stat().st_size
    elif args.length:
        length = args.length
    else:
        parser.error("provide either --dmg-path or --length")

    notes = args.notes_file.read_text(encoding="utf-8") if args.notes_file else ""
    existing = args.existing.read_text(encoding="utf-8") if args.existing and args.existing.is_file() else None

    xml_out = build_appcast(
        version=args.version,
        build=args.build,
        dmg_url=args.dmg_url,
        length=length,
        ed_signature=args.ed_signature,
        min_macos=args.min_macos,
        notes_text=notes,
        existing_xml=existing,
    )
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(xml_out, encoding="utf-8")
        print(f"OK: wrote {args.out}")
    else:
        sys.stdout.write(xml_out)


if __name__ == "__main__":
    main()
