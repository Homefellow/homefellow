#!/usr/bin/env python3
"""What a Homefellow release must carry, checked before it is cut (scripts/release-preflight.sh).

Two kinds of check, Python standard library only, no network:

  wiring     the repository: the iPhone's iCloud Documents container (automatic backups), the share extension
             embedded in the iPhone app, the Mac's Sparkle updater (package, feed, public key, the app starting it)
             and the Mac's iCloud Documents folder.
  profiles   the provisioning profiles the release scripts sign with: the iPhone app's and the share extension's
             (apps/ios/scripts/release-mac.sh) and the Mac's Developer ID one (apps/macos/scripts/release-dmg.sh).
             Each must allow what the app uses: iCloud Documents with the app's container, the app group the share
             extension hands files through, and be unexpired. A profile without push (aps-environment) is reported,
             not refused: push wake waits on the relay too (services/wake/DEPLOY.md).

  python3 scripts/lib/release_capabilities.py wiring [--root DIR]
  python3 scripts/lib/release_capabilities.py profiles --ios-app P --ios-share P --mac-app P
  python3 scripts/lib/release_capabilities.py --self-test

Exit status 0 when everything holds, 1 with each failure on stderr.
"""

from __future__ import annotations

import argparse
import base64
import os
import pathlib
import plistlib
import re
import sys
import tempfile
from datetime import datetime, timedelta, timezone

APP_ID = "org.homefellow.app"
SHARE_APP_ID = "org.homefellow.app.ShareExtension"
APP_GROUP = "group.org.homefellow.app"
ICLOUD_CONTAINER = "iCloud.org.homefellow.app"
SPARKLE_URL = "https://github.com/sparkle-project/Sparkle"


class Checks:
    def __init__(self) -> None:
        self.failures: list[str] = []
        self.notes: list[str] = []

    def need(self, ok: bool, message: str) -> None:
        if not ok:
            self.failures.append(message)

    def note(self, message: str) -> None:
        self.notes.append(message)


# ---- the repository -------------------------------------------------------------------------------------------


def _read(root: pathlib.Path, rel: str, checks: Checks) -> str:
    path = root / rel
    if not path.is_file():
        checks.need(False, f"{rel} is missing")
        return ""
    return path.read_text(encoding="utf-8")


def _plist(root: pathlib.Path, rel: str, checks: Checks) -> dict:
    text = _read(root, rel, checks)
    if not text:
        return {}
    try:
        return plistlib.loads(text.encode("utf-8"))
    except Exception as exc:  # noqa: BLE001 - any parse failure is a failed check
        checks.need(False, f"{rel} is not a property list ({exc})")
        return {}


def _xcconfig(text: str, key: str) -> str | None:
    """The last plain assignment of `key` in an xcconfig, with `$()` (the comment guard) removed."""
    value = None
    for line in text.splitlines():
        m = re.match(rf"^\s*{re.escape(key)}\s*=\s*(.*?)\s*$", line)
        if m:
            value = m.group(1).replace("$()", "")
    return value


def sparkle_key_ok(key: str) -> bool:
    """A Sparkle EdDSA public key: base64 of 32 bytes (what `generate_keys` prints)."""
    try:
        return len(base64.b64decode(key, validate=True)) == 32
    except Exception:  # noqa: BLE001
        return False


def sparkle_settings(root: pathlib.Path, env: dict[str, str], c: Checks) -> tuple[str, str]:
    """The build settings used by the source and packaged app checks."""
    xc = _read(root, "apps/macos/Config/Homefellow.xcconfig", c)
    local = root / "apps/macos/Config/Local.xcconfig"
    local_text = local.read_text(encoding="utf-8") if local.is_file() else ""

    def value(name: str) -> str:
        return env.get(name) or _xcconfig(local_text, name) or _xcconfig(xc, name) or ""

    return value("HF_SPARKLE_FEED_URL"), value("HF_SPARKLE_PUBLIC_KEY")


def check_wiring(root: pathlib.Path, env: dict[str, str]) -> Checks:
    c = Checks()

    # iPhone: iCloud Documents (automatic backups, apps/ios/Core/Phone/Backups.swift).
    ent = _plist(root, "apps/ios/Config/Homefellow.entitlements", c)
    for key in ("com.apple.developer.icloud-container-identifiers", "com.apple.developer.ubiquity-container-identifiers"):
        c.need(ICLOUD_CONTAINER in ent.get(key, []), f"apps/ios/Config/Homefellow.entitlements: {key} lacks {ICLOUD_CONTAINER}")
    c.need("CloudDocuments" in ent.get("com.apple.developer.icloud-services", []),
           "apps/ios/Config/Homefellow.entitlements: com.apple.developer.icloud-services lacks CloudDocuments")
    c.need(APP_GROUP in ent.get("com.apple.security.application-groups", []),
           f"apps/ios/Config/Homefellow.entitlements lacks the app group {APP_GROUP}")

    ios = _read(root, "apps/ios/project.yml", c)
    c.need(bool(re.search(rf"NSUbiquitousContainers:\s*\n\s+{re.escape(ICLOUD_CONTAINER)}:", ios)),
           f"apps/ios/project.yml: Info.plist lacks NSUbiquitousContainers for {ICLOUD_CONTAINER} (the iCloud Drive folder)")
    # The share extension: embedded and signed in the app.
    c.need(bool(re.search(r"-\s*target:\s*HomefellowShare\s*\n\s+embed:\s*true", ios)),
           "apps/ios/project.yml: the app no longer embeds the HomefellowShare extension")
    c.need("HomefellowShare:" in ios and "type: app-extension" in ios,
           "apps/ios/project.yml: the HomefellowShare app-extension target is gone")
    share_ent = _plist(root, "apps/ios/ShareExtension/ShareExtension.entitlements", c)
    c.need(APP_GROUP in share_ent.get("com.apple.security.application-groups", []),
           f"apps/ios/ShareExtension/ShareExtension.entitlements lacks the app group {APP_GROUP}")

    release_mac = _read(root, "apps/ios/scripts/release-mac.sh", c)
    c.need("com.apple.developer.ubiquity-container-identifiers" in release_mac,
           "apps/ios/scripts/release-mac.sh does not sign with ubiquity-container-identifiers (no iCloud folder)")
    c.need("IOS_ALLOW_MISSING_CAPABILITIES" in release_mac,
           "apps/ios/scripts/release-mac.sh does not refuse a build without iCloud Documents or the share extension")

    # Mac: Sparkle.
    mac = _read(root, "apps/macos/project.yml", c)
    c.need(SPARKLE_URL in mac and bool(re.search(r"^packages:\s*\n\s+Sparkle:", mac, re.M)),
           "apps/macos/project.yml has no Sparkle package")
    c.need(bool(re.search(r"-\s*package:\s*Sparkle\b", mac)), "apps/macos/project.yml: the app does not depend on Sparkle")
    for key in ("SUFeedURL", "SUPublicEDKey"):
        c.need(bool(re.search(rf"^\s+{key}:", mac, re.M)), f"apps/macos/project.yml: Info.plist lacks {key}")
    c.need(bool(re.search(rf"NSUbiquitousContainers:\s*\n\s+{re.escape(ICLOUD_CONTAINER)}:", mac)),
           f"apps/macos/project.yml: Info.plist lacks NSUbiquitousContainers for {ICLOUD_CONTAINER}")

    feed, key = sparkle_settings(root, env, c)
    c.need(feed.startswith("https://"), "the Mac's Sparkle feed (HF_SPARKLE_FEED_URL, apps/macos/Config/Homefellow.xcconfig) is not an https address")
    c.need(sparkle_key_ok(key),
           "the Mac's Sparkle public key (HF_SPARKLE_PUBLIC_KEY, apps/macos/Config/Homefellow.xcconfig) is unset or not "
           "a 32-byte EdDSA key: a Mac release would never accept an update (run Sparkle's generate_keys, commit the public key)")

    swift = "\n".join(p.read_text(encoding="utf-8", errors="replace") for p in sorted((root / "apps/macos").rglob("*.swift"))
                      if "/Generated/" not in str(p) and "/build" not in str(p))
    c.need("SPUStandardUpdaterController" in swift, "the Mac app never makes a Sparkle updater (SPUStandardUpdaterController)")
    c.need(bool(re.search(r"MacUpdateCommands\(\)", swift)),
           "the Mac app never starts its updater: add MacUpdateCommands() to HomefellowMacApp's .commands")

    release_dmg = _read(root, "apps/macos/scripts/release-dmg.sh", c)
    c.need("SUPublicEDKey" in release_dmg, "apps/macos/scripts/release-dmg.sh does not check the built app's Sparkle key")
    c.need("MACOS_ALLOW_NO_ICLOUD" in release_dmg,
           "apps/macos/scripts/release-dmg.sh does not refuse a build without iCloud Documents")
    return c


# ---- provisioning profiles ------------------------------------------------------------------------------------


def profile_plist(data: bytes) -> dict:
    """The property list inside a provisioning profile (a CMS envelope around plain XML): read without verifying the
    signature, which `codesign` does when signing; this only asks what the profile allows."""
    start = data.find(b"<?xml")
    end = data.find(b"</plist>", start)
    if start < 0 or end < 0:
        raise ValueError("no property list inside")
    profile = plistlib.loads(data[start:end + len(b"</plist>")])
    if not isinstance(profile, dict) or not isinstance(profile.get("Entitlements"), dict):
        raise ValueError("missing profile or entitlements")
    team = _list(profile.get("TeamIdentifier"))
    if len(team) != 1 or not isinstance(team[0], str) or not team[0].strip():
        raise ValueError("missing or ambiguous team identifier")
    return profile


def _list(value) -> list:
    if value is None:
        return []
    return value if isinstance(value, list) else [value]


def _expiry(c: Checks, name: str, p: dict, now: datetime) -> None:
    exp = p.get("ExpirationDate")
    if not isinstance(exp, datetime):
        c.need(False, f"{name}: no expiry date")
        return
    exp = exp if exp.tzinfo else exp.replace(tzinfo=timezone.utc)
    c.need(exp > now, f"{name}: expired {exp:%Y-%m-%d}")
    if now < exp < now + timedelta(days=30):
        c.note(f"{name}: expires {exp:%Y-%m-%d}, within 30 days")


def _icloud(c: Checks, name: str, ent: dict) -> None:
    containers = _list(ent.get("com.apple.developer.icloud-container-identifiers"))
    ubiquity = _list(ent.get("com.apple.developer.ubiquity-container-identifiers"))
    services = _list(ent.get("com.apple.developer.icloud-services"))
    c.need(ICLOUD_CONTAINER in containers,
           f"{name}: no iCloud container {ICLOUD_CONTAINER}: automatic backups would never be written")
    c.need(ICLOUD_CONTAINER in ubiquity or "*" in ubiquity or not ubiquity and ICLOUD_CONTAINER in containers,
           f"{name}: iCloud Documents (ubiquity container) not allowed for {ICLOUD_CONTAINER}")
    c.need("CloudDocuments" in services or "*" in services,
           f"{name}: the iCloud service CloudDocuments is not allowed")


def check_profiles(ios_app: bytes | None, ios_share: bytes | None, mac_app: bytes | None,
                   now: datetime | None = None) -> Checks:
    c = Checks()
    now = now or datetime.now(timezone.utc)
    team = None

    if ios_app is None:
        c.need(False, "the iPhone app's profile (ios-homefellow.mobileprovision) was not found")
    else:
        name = "iPhone app profile"
        try:
            p = profile_plist(ios_app)
        except Exception as exc:  # noqa: BLE001
            c.need(False, f"{name}: unreadable ({exc})")
            p = {}
        if p:
            ent = p.get("Entitlements", {})
            c.need("iOS" in _list(p.get("Platform")), f"{name}: not an iOS profile")
            team = _list(p["TeamIdentifier"])[0]
            c.need(ent.get("application-identifier") == f"{team}.{APP_ID}", f"{name}: not for {APP_ID}")
            _expiry(c, name, p, now)
            _icloud(c, name, ent)
            c.need(APP_GROUP in _list(ent.get("com.apple.security.application-groups")),
                   f"{name}: no app group {APP_GROUP}: the share extension can't hand files to the app")
            if not ent.get("aps-environment"):
                c.note(f"{name}: no push (aps-environment): push wake stays off (services/wake/DEPLOY.md)")

    if ios_share is None:
        c.need(False, "the share extension's profile (ios-homefellow-share.mobileprovision) was not found: "
                      "the release would ship without Share → Homefellow")
    else:
        name = "share extension profile"
        try:
            p = profile_plist(ios_share)
        except Exception as exc:  # noqa: BLE001
            c.need(False, f"{name}: unreadable ({exc})")
            p = {}
        if p:
            ent = p.get("Entitlements", {})
            c.need("iOS" in _list(p.get("Platform")), f"{name}: not an iOS profile")
            share_team = _list(p["TeamIdentifier"])[0]
            c.need(team is None or share_team == team, f"{name}: a different team from the app's")
            c.need(ent.get("application-identifier") == f"{share_team}.{SHARE_APP_ID}", f"{name}: not for {SHARE_APP_ID}")
            c.need(APP_GROUP in _list(ent.get("com.apple.security.application-groups")), f"{name}: no app group {APP_GROUP}")
            _expiry(c, name, p, now)

    if mac_app is None:
        c.need(False, "the Mac's Developer ID profile (macos-homefellow.provisionprofile) was not found: "
                      "the Mac would ship with no iCloud Drive folder and no automatic backups")
    else:
        name = "Mac profile"
        try:
            p = profile_plist(mac_app)
        except Exception as exc:  # noqa: BLE001
            c.need(False, f"{name}: unreadable ({exc})")
            p = {}
        if p:
            ent = p.get("Entitlements", {})
            mac_team = _list(p["TeamIdentifier"])[0]
            app_id = ent.get("com.apple.application-identifier") or ent.get("application-identifier")
            c.need(app_id == f"{mac_team}.{APP_ID}", f"{name}: not for {APP_ID}")
            c.need("macOS" in _list(p.get("Platform")) or "OSX" in _list(p.get("Platform")), f"{name}: not a Mac profile")
            _expiry(c, name, p, now)
            _icloud(c, name, ent)
    return c


# ---- the command line ----------------------------------------------------------------------------------------


def _report(c: Checks, what: str) -> int:
    for n in c.notes:
        print(f"NOTE: {n}")
    if c.failures:
        for f in c.failures:
            print(f"FAIL: {f}", file=sys.stderr)
        return 1
    print(f"  OK {what}")
    return 0


def _fake_profile(ent: dict, *, team: str = "ABCDE12345", days: int = 200, platform: str = "iOS") -> bytes:
    body = plistlib.dumps({
        "TeamIdentifier": [team],
        "Platform": [platform],
        "ExpirationDate": datetime.now(timezone.utc).replace(tzinfo=None) + timedelta(days=days),
        "Entitlements": ent,
    })
    return b"\x30\x80\x06\x09junk-cms-header" + body + b"\x00\x00trailing-signature"


def self_test() -> None:
    t = "ABCDE12345"
    icloud = {
        "com.apple.developer.icloud-container-identifiers": [ICLOUD_CONTAINER],
        "com.apple.developer.ubiquity-container-identifiers": [ICLOUD_CONTAINER],
        "com.apple.developer.icloud-services": ["CloudDocuments", "CloudKit"],
    }
    app = _fake_profile({"application-identifier": f"{t}.{APP_ID}", "com.apple.security.application-groups": [APP_GROUP],
                         "aps-environment": "production", **icloud})
    share = _fake_profile({"application-identifier": f"{t}.{SHARE_APP_ID}", "com.apple.security.application-groups": [APP_GROUP]})
    mac = _fake_profile({"com.apple.application-identifier": f"{t}.{APP_ID}", **icloud}, platform="OSX")

    good = check_profiles(app, share, mac)
    assert not good.failures, good.failures

    # No iCloud on the iPhone: refused, and the message says why.
    bare = _fake_profile({"application-identifier": f"{t}.{APP_ID}", "com.apple.security.application-groups": [APP_GROUP]})
    r = check_profiles(bare, share, mac)
    assert any("automatic backups" in f for f in r.failures), r.failures
    assert any("aps-environment" in n for n in r.notes), r.notes
    # No share profile: refused.
    r = check_profiles(app, None, mac)
    assert any("Share → Homefellow" in f for f in r.failures), r.failures
    # No app group on the app: refused.
    no_group = _fake_profile({"application-identifier": f"{t}.{APP_ID}", **icloud})
    assert any("app group" in f for f in check_profiles(no_group, share, mac).failures)
    # Share profile of another team: refused.
    other = _fake_profile({"application-identifier": f"ZZZZZ99999.{SHARE_APP_ID}", "com.apple.security.application-groups": [APP_GROUP]},
                          team="ZZZZZ99999")
    assert any("different team" in f for f in check_profiles(app, other, mac).failures)
    # Expired: refused.
    old = _fake_profile({"application-identifier": f"{t}.{SHARE_APP_ID}", "com.apple.security.application-groups": [APP_GROUP]}, days=-1)
    assert any("expired" in f for f in check_profiles(app, old, mac).failures)
    # Mac without a profile, or one without iCloud: refused.
    assert any("Developer ID profile" in f for f in check_profiles(app, share, None).failures)
    mac_bare = _fake_profile({"com.apple.application-identifier": f"{t}.{APP_ID}"}, platform="OSX")
    assert any("automatic backups" in f for f in check_profiles(app, share, mac_bare).failures)
    # An iPhone profile given as the Mac's: refused.
    assert any("not a Mac profile" in f for f in check_profiles(app, share, _fake_profile({"com.apple.application-identifier": f"{t}.{APP_ID}", **icloud})).failures)
    # Garbage: refused, not crashed.
    assert any("unreadable" in f for f in check_profiles(b"nope", share, mac).failures)

    # A plist alone supplies no capabilities. Check all three even if one is bad.
    for invalid in ({}, [], {"TeamIdentifier": [t], "Entitlements": []},
                    {"TeamIdentifier": [""], "Entitlements": {}}):
        blob = plistlib.dumps(invalid)
        r = check_profiles(blob, blob, blob)
        assert len(r.failures) == 3, r.failures
    other_platform = _fake_profile(
        {"application-identifier": f"{t}.{SHARE_APP_ID}", "com.apple.security.application-groups": [APP_GROUP]},
        platform="OSX",
    )
    assert any("not an iOS profile" in f for f in check_profiles(app, other_platform, mac).failures)

    # Sparkle keys: 32 bytes of base64 only.
    assert sparkle_key_ok(base64.b64encode(bytes(32)).decode())
    assert not sparkle_key_ok("")
    assert not sparkle_key_ok(base64.b64encode(bytes(64)).decode())
    assert not sparkle_key_ok("not base64!")
    assert _xcconfig("A = 1\nHF_X = https:/$()/a.org/x\n", "HF_X") == "https://a.org/x"

    # The wiring check against a copy of the repository: the real tree must at least parse; a tree with the iCloud
    # container taken out of the iPhone's entitlements must be refused for it.
    root = pathlib.Path(__file__).resolve().parents[2]
    with tempfile.TemporaryDirectory() as td:
        tmp = pathlib.Path(td)
        for rel in ("apps/ios/Config/Homefellow.entitlements", "apps/ios/project.yml",
                    "apps/ios/ShareExtension/ShareExtension.entitlements", "apps/ios/scripts/release-mac.sh",
                    "apps/macos/project.yml", "apps/macos/Config/Homefellow.xcconfig", "apps/macos/scripts/release-dmg.sh"):
            (tmp / rel).parent.mkdir(parents=True, exist_ok=True)
            (tmp / rel).write_text((root / rel).read_text(encoding="utf-8"), encoding="utf-8")
        ent_path = tmp / "apps/ios/Config/Homefellow.entitlements"
        ent = plistlib.loads(ent_path.read_bytes())
        ent.pop("com.apple.developer.ubiquity-container-identifiers", None)
        ent_path.write_bytes(plistlib.dumps(ent))
        yml = tmp / "apps/ios/project.yml"
        yml.write_text(re.sub(r"(-\s*target:\s*HomefellowShare\s*\n\s+embed:\s*)true", r"\1false", yml.read_text()), encoding="utf-8")
        # Exercise the missing-key case even when the release public key is committed.
        xc = tmp / "apps/macos/Config/Homefellow.xcconfig"
        xc.write_text(re.sub(r"(?m)^HF_SPARKLE_PUBLIC_KEY[ \t]*=.*$", "HF_SPARKLE_PUBLIC_KEY =", xc.read_text()), encoding="utf-8")
        r = check_wiring(tmp, {})
        assert any("ubiquity-container-identifiers lacks" in f for f in r.failures), r.failures
        assert any("embeds the HomefellowShare" in f for f in r.failures), r.failures
        assert any("never makes a Sparkle updater" in f for f in r.failures), r.failures
        assert any("public key" in f for f in r.failures), r.failures
        assert not any("Sparkle package" in f for f in r.failures), r.failures
        r = check_wiring(tmp, {"HF_SPARKLE_PUBLIC_KEY": base64.b64encode(bytes(32)).decode()})
        assert not any("public key" in f for f in r.failures), r.failures
    print("OK: scripts/lib/release_capabilities.py --self-test passed")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--self-test", action="store_true")
    sub = ap.add_subparsers(dest="cmd")
    w = sub.add_parser("wiring")
    w.add_argument("--root", type=pathlib.Path, default=pathlib.Path(__file__).resolve().parents[2])
    p = sub.add_parser("profiles")
    p.add_argument("--ios-app", type=pathlib.Path)
    p.add_argument("--ios-share", type=pathlib.Path)
    p.add_argument("--mac-app", type=pathlib.Path)
    args = ap.parse_args()

    if args.self_test:
        self_test()
        return 0
    if args.cmd == "wiring":
        return _report(check_wiring(args.root, dict(os.environ)), "release wiring: iCloud Documents, share extension, Sparkle")
    if args.cmd == "profiles":
        def load(path: pathlib.Path | None) -> bytes | None:
            return path.read_bytes() if path and path.is_file() else None
        return _report(check_profiles(load(args.ios_app), load(args.ios_share), load(args.mac_app)),
                       "signing profiles: iCloud Documents, app group, share extension, Mac Developer ID")
    ap.print_usage(sys.stderr)
    return 64


if __name__ == "__main__":
    sys.exit(main())
