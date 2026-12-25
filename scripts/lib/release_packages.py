"""Inspect pre-tag candidate files without installing or running any supplied binary."""
import json
import os
from pathlib import Path, PurePosixPath
import plistlib
import re
import subprocess
import tarfile
from urllib.parse import urlsplit
from zipfile import ZipFile

import release_capabilities as apple

ROOT = Path(__file__).resolve().parents[2]
WORKERS = {"mailbox": ("household", "index"), "wake": ("shard", "limit", "tally")}
PACKAGES = {"ios", "macos", "android", "bundle", "node", *WORKERS, *(key + "-js" for key in WORKERS)}


def need(condition, message):
    if not condition:
        raise ValueError(message)


def stable_origin(address):
    """Verify a distribution default, allowing explicitly reviewed self-hosted services."""
    url = urlsplit(address)
    return bool(re.fullmatch(r"https://[a-zA-Z0-9.-]+(:[0-9]+)?", address)
                and url.hostname and not url.hostname.endswith(".")
                and url.port != 0 and not url.hostname.split(".")[0].endswith("-staging"))


def bundle(archive, base, version, mac=False, share=False):
    """Read one app or extension, including its own executable and embedded profile."""
    info = plistlib.loads(archive.read(base + "Info.plist"))
    app = "HomefellowShare" if share else "Homefellow"
    identifier = apple.SHARE_APP_ID if share else apple.APP_ID
    platform = "MacOSX" if mac else "iPhoneOS"
    need(info["CFBundleIdentifier"] == identifier and info["CFBundleExecutable"] == app
         and info["CFBundleSupportedPlatforms"] == [platform], f"Unexpected app or platform in {base}")
    need(info["CFBundleShortVersionString"] == version
         and re.fullmatch(r"[0-9]+(?:\.[0-9]+){0,2}", info["CFBundleVersion"]),
         f"Incorrect version in {base}")
    binary = base + ("MacOS/" if mac else "") + app
    for name in (binary, base + "_CodeSignature/CodeResources"):
        need(archive.getinfo(name).file_size > 0, f"Empty {name}")
    with archive.open(binary) as image:
        need(image.read(4) in (b"\xcf\xfa\xed\xfe", b"\xca\xfe\xba\xbe", b"\xca\xfe\xba\xbf"),
             f"Expected an Apple executable in {base}")
    privacy = base + ("Resources/" if mac else "") + "PrivacyInfo.xcprivacy"
    config = "macos/Config" if mac else "ios/ShareExtension" if share else "ios/Config"
    source = ROOT / "apps" / config / "PrivacyInfo.xcprivacy"
    need(plistlib.loads(archive.read(privacy)) == plistlib.loads(source.read_bytes()),
         f"Wrong privacy manifest in {base}")
    if share:
        need(info["NSExtension"]["NSExtensionPointIdentifier"] == "com.apple.share-services",
             "Incorrect share extension")
    else:
        folder = info["NSUbiquitousContainers"][apple.ICLOUD_CONTAINER]
        need(folder["NSUbiquitousContainerName"] == "Homefellow"
             and folder["NSUbiquitousContainerIsDocumentScopePublic"] is True,
             "Missing public iCloud folder")
        need(not info["HFBuildLabel"] and info.get("HFChannel", "production") == "production"
             and stable_origin(info["HFMailboxAddress"])
             and info["HFMailboxAddress"] == os.getenv("HF_MAILBOX_ADDRESS", "https://mailbox.homefellow.org"),
             f"Unexpected build label or mailbox in {base}")
    profile = archive.read(base + ("embedded.provisionprofile" if mac else "embedded.mobileprovision"))
    ent = apple.profile_plist(profile)["Entitlements"]
    for name in ("get-task-allow", "com.apple.security.get-task-allow"):
        need(ent.get(name, False) is False, f"Development profile in {base}")
    return info, profile


def apple_packages(ios, macos, version, settings):
    with ZipFile(ios) as phone, ZipFile(macos) as mac:
        for archive in (phone, mac):
            names = archive.namelist()
            need(len(set(names)) == len(names), "Repeated Apple package member")
            need(all(not PurePosixPath(name).is_absolute() and ".." not in PurePosixPath(name).parts for name in names),
                 "Invalid Apple package path")
            need(not any(".xctest/" in p or p.endswith(".xctest") for p in names),
                 "Packaged Apple test bundle")
        base = "Payload/Homefellow.app/"
        app, phone_profile = bundle(phone, base, version)
        extension, share_profile = bundle(phone, base + "PlugIns/HomefellowShare.appex/", version, share=True)
        need(extension["CFBundleVersion"] == app["CFBundleVersion"], "Share extension build differs")
        desktop = "Homefellow.app/Contents/"
        info, mac_profile = bundle(mac, desktop, version, mac=True)
        need(any(re.fullmatch(re.escape(desktop) + r"Frameworks/Sparkle\.framework/Versions/[^/]+/Sparkle", name)
                 and mac.getinfo(name).file_size for name in mac.namelist()), "Missing Sparkle framework")
        feed, key = settings
        need(feed.startswith("https://") and apple.sparkle_key_ok(key)
             and (info["SUFeedURL"], info["SUPublicEDKey"]) == (feed, key),
             "Mac update settings differ from the approved inputs")
        profiles = apple.check_profiles(phone_profile, share_profile, mac_profile)
        need(not profiles.failures, "Embedded profile checks failed: " + ", ".join(profiles.failures))
        need(app.get("HFWakeRelay", "") == os.getenv("HF_WAKE_RELAY", ""), "Unreviewed wake relay")
        if app.get("HFWakeRelay"):
            need(stable_origin(app["HFWakeRelay"]) and app["HFPushEnvironment"] == "production",
                 "Unexpected push settings")
            need(apple.profile_plist(phone_profile)["Entitlements"].get("aps-environment") == "production",
                 "The selected wake relay requires push")


def node_package(path, version):
    name = re.fullmatch(r"homefellow-node-" + re.escape(version)
                        + r"-(linux|darwin)-(aarch64|x86_64)\.tar\.gz", path.name)
    need(name, "Incorrect Home Node archive name or version")
    with tarfile.open(path, mode="r:gz") as package:
        members = package.getmembers()
        need(len(members) == 1 and members[0].name == "homefellow-node" and members[0].isfile()
             and members[0].mode & 0o111, "Unexpected Home Node package contents")
        header = package.extractfile(members[0]).read(64)
        if name[1] == "linux":
            machine = {"x86_64": 62, "aarch64": 183}[name[2]]
            valid = (header.startswith(b"\x7fELF\x02\x01")
                     and int.from_bytes(header[18:20], "little") == machine)
        else:
            cpu = {"x86_64": 0x01000007, "aarch64": 0x0100000c}[name[2]]
            valid = (header.startswith(b"\xcf\xfa\xed\xfe")
                     and int.from_bytes(header[4:8], "little") == cpu)
        need(len(header) == 64 and valid, "Wrong Home Node architecture")


def android_contents(apk, bundle_file):
    """The same Gradle release must supply the code, assets and libraries in both forms."""
    with ZipFile(apk) as client, ZipFile(bundle_file) as package:
        names = package.namelist()
        need(len(set(names)) == len(names), "Duplicate Android bundle entry")
        for name in ("BundleConfig.pb", "base/manifest/AndroidManifest.xml", "base/dex/classes.dex"):
            need(package.getinfo(name).file_size, f"Missing bundle member {name}")
        want = {}
        for name in client.namelist():
            if name.startswith(("assets/", "lib/")) and not name.startswith("assets/dexopt/"):
                want["base/" + name] = name
            elif re.fullmatch(r"classes[0-9]*\.dex", name):
                want["base/dex/" + name] = name
        actual = {s for s in names if s.startswith(("base/assets/", "base/lib/", "base/dex/"))}
        need(actual == set(want), "Inconsistent Android bundle file set")
        for entry, name in want.items():
            need(client.read(name) == package.read(entry), f"Different Android bundle content in {entry}")


def signed_bundle(path):
    # jarsigner may return success on an unsigned archive.
    output = subprocess.check_output(
        ["jarsigner", "-J-Duser.language=en", "-J-Duser.country=US", "-verify", path],
        text=True, stderr=subprocess.STDOUT,
    )
    need("jar verified." in output.splitlines() and "unsigned entries" not in output,
         "Missing or incomplete Android bundle signature")


def worker(kind, module, entry):
    """Inspect the compiled exports without instantiating the supplied module."""
    script = """
        const bytes = require('node:fs').readFileSync(process.argv[1])
        const symbols = WebAssembly.Module.exports(new WebAssembly.Module(bytes))
        console.log(JSON.stringify(symbols.filter(x => x.kind === 'function').map(x => x.name)))
    """
    exports = json.loads(subprocess.check_output(["node", "-e", script, module], text=True))
    expected = {"fetch", *(name + "_fetch" for name in WORKERS[kind])}
    need(expected <= set(exports), f"Incorrect {kind} Worker exports")
    js = entry.read_bytes()
    subprocess.run(["node", "--input-type=module", "--check"], input=js, check=True)
    symbols = set(re.findall(rb"\bas\s+(\w+)\b", js))
    need(b"index_bg.wasm" in js and all(name.title().encode() in symbols for name in WORKERS[kind]),
         f"Missing or mismatched {kind} Worker loader")
    hooks = (rb"homefellow-test-|hf-context|fail_write|abandon_upload|sweep_age|reset_mem|"
             rb"rows_written|on purpose|wake-test-|/test/sweep|/test/limit-rows")
    need(not any(re.search(hooks, data) for data in (js, module.read_bytes())), f"Test hooks in {kind}")


def verify(files, version):
    need(set(files) == PACKAGES, "Missing or unexpected candidate packages")
    settings = apple.sparkle_settings(ROOT, dict(os.environ), apple.Checks())
    apple_packages(files["ios"], files["macos"], version, settings)
    subprocess.run([ROOT / "apps/android/scripts/verify-apk.sh", "--signed", "--version-name",
                    version, files["android"]], check=True)
    android_contents(files["android"], files["bundle"])
    signed_bundle(files["bundle"])
    node_package(files["node"], version)
    for kind in WORKERS:
        worker(kind, files[kind], files[kind + "-js"])


def browser(parent, plan):
    """Use the lab's own file-set digests, preserving the 'dist' path prefix."""
    lab = ROOT / "apps/web"
    script = """
        import { readFileSync } from 'node:fs'
        import { source } from './scripts/client-state.mjs'
        import { fingerprint, sha } from './scripts/review-state.mjs'
        const inputs = await source()
        process.chdir(process.argv[1])
        const app = await fingerprint('dist')
        const wasm = sha(readFileSync('dist/core.wasm'))
        console.log(JSON.stringify({app, wasm, source: inputs}))
    """
    current = json.loads(subprocess.check_output(
        ["node", "--input-type=module", "--eval", script, str(parent)], cwd=lab, text=True
    ))
    need(all(plan[key] == current[key] for key in ("app", "wasm", "source")),
         "Browser files differ from the tested bundle or checkout")
