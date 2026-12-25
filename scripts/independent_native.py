#!/usr/bin/env python3
"""Make a reviewable source patch for independent native builds. No signing or network."""

import argparse
import difflib
import json
import os
from pathlib import Path
import plistlib
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from services.links import build as links


def require(condition, message):
    if not condition:
        raise ValueError(message)


def check_host(host):
    require(len(host) <= 253 and re.fullmatch(rf"{links.LABEL}(?:\.{links.LABEL})+", host)
            and host.rsplit(".", 1)[1][0].isalpha(), "use a lowercase DNS host")
    require(host != "homefellow.org" and not host.endswith(".homefellow.org"),
            "use your own service host")


def check_url(value, *, folder=False):
    # A narrow grammar also makes these safe as quoted Swift, Kotlin and YAML literals.
    require(isinstance(value, str) and len(value) <= 256, "expected an HTTPS URL")
    parts = re.fullmatch(r"https://([a-z0-9.-]+)(?::([1-9][0-9]{0,4}))?((?:/[a-zA-Z0-9_~.-]+)*)", value)
    require(parts, "expected an HTTPS URL without a trailing slash")
    host, port, path = parts.groups()
    check_host(host)
    require(not port or int(port) <= 65535, "invalid port")
    require(not path or (folder and not {".", ".."}.intersection(path.split("/"))),
            "only models may specify a folder")


def read_settings(link_file, native_file):
    profile = links.read_profile(link_file)
    check_host(profile["host"])
    require(profile["scheme"] not in {"homefellow", "homefellow-dev", "homefellow-staging"},
            "choose an independent scheme")
    require(len(profile["appleAppIds"]) == 1, "use one Apple app ID shared by iOS and macOS")
    team, bundle = profile["appleAppIds"][0].split(".", 1)
    require(re.fullmatch(r"[a-zA-Z][a-zA-Z0-9-]*(?:\.[a-zA-Z0-9][a-zA-Z0-9-]*)+", bundle),
            "use a reverse DNS Apple bundle ID")
    for name in (bundle, profile["androidPackage"]):
        require(not (name.lower() + ".").startswith("org.homefellow."), "choose an independent application ID")
    settings = json.loads(native_file.read_text(encoding="utf-8"), object_pairs_hook=links.unique_object)
    require(isinstance(settings, dict) and set(settings) == {"mailbox", "wake", "models", "relay"},
            "specify mailbox, wake, models and relay")
    check_url(settings["mailbox"])
    if settings["models"] is not None:
        check_url(settings["models"], folder=True)
    if settings["relay"] is not None:
        check_url(settings["relay"])
    wake = settings["wake"]
    if wake is not None:
        require(isinstance(wake, dict) and set(wake) == {"origin", "environment"}
                and wake["environment"] in ("development", "production"),
                "wake needs origin and APNs environment")
        check_url(wake["origin"])
        require(wake["origin"].removesuffix(":443") != settings["mailbox"].removesuffix(":443"),
                "use separate mailbox and wake origins")
    return dict(profile, **settings, team=team, bundle=bundle)


def once(source, pattern, replacement):
    updated, count = re.subn(pattern, lambda _: replacement, source, flags=re.M)
    require(count == 1, "source shape changed or already patched: " + pattern)
    return updated


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def apple_project(platform, settings):
    spec = read(f"apps/{platform}/project.yml")
    spec = spec.replace("org.homefellow.app", settings["bundle"])
    spec = once(spec, r'bundleIdPrefix: org\.homefellow$', 'bundleIdPrefix: "' + settings["bundle"].rsplit(".", 1)[0] + '"')
    spec = once(spec, 'DEVELOPMENT_TEAM: ""$', f'DEVELOPMENT_TEAM: "{settings["team"]}"')
    spec = once(spec, r'    CODE_SIGN_IDENTITY: "-"\n', '')
    spec = once(spec, r'CFBundleURLSchemes: \[homefellow\]', f'CFBundleURLSchemes: ["{settings["scheme"]}"]')
    spec = once(spec, 'HFChannel: production$', 'HFChannel: independent')
    wake = settings["wake"] if platform == "ios" else None
    fields = dict(HFMailboxAddress=settings["mailbox"], HFModelBaseURL=settings["models"] or "",
                  HFWakeRelay=wake["origin"] if wake else "", HFBuildLabel="independent")
    if platform == "ios":
        fields["HFPushEnvironment"] = wake["environment"] if wake else ""
    else:
        # No Sparkle framework, feed or public key in the independent target.
        spec = once(spec, r"^# Sparkle:.*\npackages:\n  Sparkle:\n(?:    .*\n){2}", "")
        spec = once(spec, r"^      # Sparkle.framework,.*\n      - package: Sparkle\n", "")
        spec = once(spec, r'^      configs:\n        Debug:\n          # .*\n          HF_SPARKLE_PUBLIC_KEY: ""\n', "")
        spec = once(spec, r"^        # Sparkle:.*\n(?:        .*\n){4}        SUEnableAutomaticChecks: true\n", "")
        require("package: Sparkle" not in spec and "SUFeedURL" not in spec, "unexpected updater")
    for key, value in fields.items():
        spec = once(spec, rf"{key}: \$\(HF_[A-Z_]+\)$", f'{key}: "{value}"')
    require(f'PRODUCT_BUNDLE_IDENTIFIER: {settings["bundle"]}\n' in spec, "missing Apple bundle ID")
    return spec


def overlay(settings):
    bundle, scheme, host = settings["bundle"], settings["scheme"], settings["host"]
    mailbox, models, relay = settings["mailbox"], settings["models"] or "", settings["relay"] or "none"
    files = {}
    for platform in ("ios", "macos"):
        files[f"apps/{platform}/project.yml"] = apple_project(platform, settings)
        # Avoid machine-local includes, even if present in the disposable build tree.
        files[f"apps/{platform}/Config/Homefellow.xcconfig"] = "// Independent settings are in project.yml.\n"

    ios = "apps/ios/Config/Homefellow.entitlements"
    mac = "apps/macos/Config/HomefellowMac.entitlements"
    share = "apps/ios/ShareExtension/ShareExtension.entitlements"
    for path in (ios, mac, share):
        ent = plistlib.loads(read(path).replace("org.homefellow.app", bundle).encode())
        if path != share:
            ent["com.apple.developer.associated-domains"] = ["applinks:" + host]
        if path == ios and settings["wake"]:
            ent["aps-environment"] = settings["wake"]["environment"]
        files[path] = plistlib.dumps(ent, sort_keys=False).decode()
    controller = "apps/ios/ShareExtension/ShareViewController.swift"
    default_group = 'return "group." + (app.hasPrefix("org.homefellow.app") ? app : "org.homefellow.app")'
    files[controller] = once(read(controller), re.escape(default_group),
                             f'precondition(app == "{bundle}")\n        return "group." + app')

    swift = "apps/apple/Sources/Values/AppleChannel.swift"
    files[swift] = once(read(swift), r"private static let build: Independent\? = nil$",
                        f'private static let build: Independent? = Independent(\n'
                        f'        bundleID: "{bundle}", scheme: "{scheme}", host: "{host}",\n'
                        f'        mailbox: "{mailbox}", relay: "{relay}"\n    )')
    gradle = "apps/android/app/build.gradle.kts"
    files[gradle] = once(read(gradle), r"val independent: IndependentBuild\? = null$",
                         f'val independent: IndependentBuild? = IndependentBuild(\n'
                         f'    packageName = "{settings["androidPackage"]}", scheme = "{scheme}", host = "{host}",\n'
                         f'    mailbox = "{mailbox}", models = "{models}", relay = "{relay}",\n)')
    manifest = "apps/android/app/src/publicLinks/AndroidManifest.xml"
    files[manifest] = once(read(manifest), 'android:pathPrefix="/join" />',
                           'android:path="/join" />\n                <data android:path="/join/" />')

    # Both clients prefer absolute catalog URLs over the build setting. Only voice
    # requires a per-file URL. The Rust voice catalog embeds this same JSON.
    for catalog in ("models", "voice_models"):
        path = f"assets/lists/{catalog}.json"
        data = json.loads(read(path))
        for entry in data["models"]:
            entry.pop("url", None)
            require(re.fullmatch(r"[a-zA-Z0-9_-][a-zA-Z0-9._-]*", entry["file"]), "unsafe model filename")
            if catalog == "voice_models" and models:
                entry["url"] = models + "/" + entry["file"]
        files[path] = json.dumps(data, indent=2, ensure_ascii=False) + "\n"
    return files


def patch(files):
    chunks = []
    for name, after in sorted(files.items()):
        before = read(name)
        require(before.endswith("\n") and after.endswith("\n"), "expected final newline in " + name)
        chunks.extend(difflib.unified_diff(before.splitlines(True), after.splitlines(True),
                                           "a/" + name, "b/" + name))
    return "".join(chunks)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("links", type=Path)
    parser.add_argument("native", type=Path)
    parser.add_argument("--output", type=Path, required=True, help="new patch outside the repository")
    args = parser.parse_args()
    try:
        require(ROOT not in args.output.resolve().parents, "keep the patch outside this repository")
        content = patch(overlay(read_settings(args.links, args.native)))
        with os.fdopen(os.open(args.output, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as output:
            output.write(content.encode())
    except (OSError, ValueError) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
