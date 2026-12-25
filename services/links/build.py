#!/usr/bin/env python3
"""Build static link files without an application server, credentials or private repository."""
import argparse
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
KEYS = {"host", "scheme", "appleAppIds", "androidPackage", "androidFingerprints"}
LABEL = r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?"
ANDROID_ID = r"[a-zA-Z][a-zA-Z0-9_]*(?:\.[a-zA-Z][a-zA-Z0-9_]*)+"
APPLE_ID = r"[A-Z0-9]{10}\.[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+"
FINGERPRINT = r"(?:[A-F0-9]{2}:){31}[A-F0-9]{2}"


def unique_object(pairs):
    obj = dict(pairs)
    if len(obj) != len(pairs):
        raise ValueError("duplicate profile field")
    return obj


def read_profile(path):
    profile = json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_object)
    if not isinstance(profile, dict) or set(profile) != KEYS:
        raise ValueError("expected " + ", ".join(sorted(KEYS)))

    def match(name, pattern, value):
        if not isinstance(value, str) or not re.fullmatch(pattern, value):
            raise ValueError("invalid " + name)

    match("host", rf"{LABEL}(?:\.{LABEL})+", profile["host"])
    if len(profile["host"]) > 253:
        raise ValueError("host exceeds 253 characters")
    match("scheme", "[a-z][a-z0-9-]{1,62}", profile["scheme"])
    if profile["scheme"] in {"http", "https", "file", "data", "javascript", "mailto", "tel", "sms", "intent"}:
        raise ValueError("choose a dedicated application scheme")
    match("androidPackage", ANDROID_ID, profile["androidPackage"])
    for name, pattern in (("appleAppIds", APPLE_ID), ("androidFingerprints", FINGERPRINT)):
        entries = profile[name]
        if not isinstance(entries, list) or not entries:
            raise ValueError("expected non-empty array for " + name)
        for entry in entries:
            match(name, pattern, entry)
        if len(entries) != len(set(entries)):
            raise ValueError("duplicate " + name)
    return profile


def generate(profile):
    apple = {"applinks": {"details": [{
        "appIDs": profile["appleAppIds"],
        "components": [{"/": p} for p in ("/join", "/join/")],
    }]}}
    android = [{
        "relation": ["delegate_permission/common.handle_all_urls"],
        "target": {"namespace": "android_app", "package_name": profile["androidPackage"],
                   "sha256_cert_fingerprints": profile["androidFingerprints"]},
    }]
    return {
        ".well-known/apple-app-site-association": json.dumps(apple, indent=2) + "\n",
        ".well-known/assetlinks.json": json.dumps(android, indent=2) + "\n",
        "join/index.html": (HERE / "index.html").read_text(),
        "join/page.js": (HERE / "page.js").read_text(),
        "join/invite.mjs": (HERE / "invite.mjs").read_text().replace(
            "__SCHEME__", profile["scheme"]).replace("__HOST__", profile["host"]),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("profile", type=Path)
    parser.add_argument("output", type=Path, help="new directory to create")
    args = parser.parse_args()
    profile = read_profile(args.profile)
    files = generate(profile)
    args.output.mkdir(parents=True, exist_ok=False)
    for name, text in files.items():
        dest = args.output / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(text, encoding="utf-8")
    print("Static files ready for https://" + profile["host"] + "/join/")


if __name__ == "__main__":
    main()
