#!/usr/bin/env python3
"""Resolve checked-in test environments and build isolated native clients. No distribution."""
import argparse
import hashlib
import ipaddress
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import sys
import time
import tomllib
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
TEST_CHANNELS = ("development", "staging")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def validate(spec):
    require(set(spec) == {*TEST_CHANNELS, "production"}, "Unexpected channels")
    for field in ("applicationId", "displayName", "label", "scheme"):
        require(len({item[field] for item in spec.values()}) == 3, f"Repeated {field}")
    require(spec["production"] == dict(applicationId="org.homefellow.app", displayName="Homefellow",
                                       scheme="homefellow", label=""), "Stable identity changed")
    for name in TEST_CHANNELS:
        require(all(spec[name].values()), "Incomplete preview identity")


def load():
    spec = json.loads((ROOT / "config/release-channels.json").read_text())
    validate(spec)
    return spec


def worker_pair(name):
    config = {"production": "wrangler.toml", "staging": "wrangler.staging.toml"}[name]
    return tuple(tomllib.loads((ROOT / "services" / s / config).read_text()) for s in ("mailbox", "wake"))


def staging(mailbox, wake, spec):
    """Require the complete route, including the internal mailbox-to-wake hop, to be isolated."""
    origins = []
    for test, stable in zip((mailbox, wake), worker_pair("production")):
        require(test["name"] == stable["name"] + "-staging", "Wrong staging Worker")
        require(test["workers_dev"] is False and test["preview_urls"] is False, "Unexpected public alias")
        for key, field in (("analytics_engine_datasets", "dataset"), ("r2_buckets", "bucket_name"),
                           ("ratelimits", "namespace_id")):
            expected = {record.get("binding", record.get("name")) for record in stable.get(key, [])}
            actual = test.get(key, [])
            require(len(actual) == len(expected) and
                    {record.get("binding", record.get("name")) for record in actual} == expected and
                    not {r[field] for r in actual}.intersection(r[field] for r in stable.get(key, [])),
                    f"Missing or shared {key}")
        route, = test["routes"]
        require(route["custom_domain"] is True and
                re.fullmatch(r"[a-z0-9-]+-staging\.[a-z0-9.-]+", route["pattern"]), "Wrong staging route")
        origins.append("https://" + route["pattern"])
    require(origins[0] != origins[1] and
            mailbox["services"] == [dict(binding="WAKE", service=wake["name"])] and
            mailbox["vars"]["WAKE_SERVICE_ORIGIN"] == origins[1] and
            json.loads(mailbox["vars"]["MAILBOX_CONFIG"])["wake_relays"] == [origins[1]], "Wrong wake binding")
    topics = json.loads(wake["vars"]["WAKE_CONFIG"])["topics"]
    require(sorted(topics) == sorted(spec[n]["applicationId"] for n in TEST_CHANNELS), "Wrong test topics")
    return tuple(origins)


def dev_address(value):
    if not value:
        return ""
    origin = urlsplit(value)
    require(origin.scheme in ("http", "https") and origin.hostname and
            origin.port != 0 and re.fullmatch(r"https?://[A-Za-z0-9.-]+(:[0-9]+)?", value),
            "Use a local mailbox origin without path, credentials or query")
    if origin.hostname != "localhost":
        address = ipaddress.ip_address(origin.hostname)
        require(address.is_loopback or any(address in ipaddress.ip_network(net) for net in
                ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16")), "Expected a local test address")
    return value


def settings(name, env, *, local=False):
    spec = load()
    require(name in TEST_CHANNELS, "Use the production preflight for distribution")
    if name == "staging":
        mail, wake = staging(*worker_pair(name), spec)
    else:
        mail, wake = dev_address(env.get("HF_MAILBOX_ADDRESS", "")), ""
    defaults = (ROOT / "apps/ios/Config/Homefellow.xcconfig").read_text().splitlines()
    model, = [s.split("=", 1)[1].strip().replace("$()", "") for s in defaults if s.startswith("HF_MODEL_BASE_URL =")]
    if local:
        require(name == "development" and re.fullmatch(r"http://127\.0\.0\.1:[0-9]+", mail),
                "Local previews require development and an explicit IPv4 loopback mailbox")
        model = ""
    result = dict(HF_CHANNEL=name, HF_MAILBOX_ADDRESS=mail, HF_WAKE_RELAY=wake,
                  HF_BUILD_LABEL=spec[name]["label"], HF_MODEL_BASE_URL=model)
    for key, value in result.items():
        for prop in (key, "ORG_GRADLE_PROJECT_" + key):
            require(env.get(prop, value) == value, f"Clear conflicting {prop}")
    return result


def apple_identity(info, cfg):
    spec = load()[cfg["HF_CHANNEL"]]
    for field, value in dict(CFBundleIdentifier=spec["applicationId"], CFBundleDisplayName=spec["displayName"],
                             HFChannel=cfg["HF_CHANNEL"], HFMailboxAddress=cfg["HF_MAILBOX_ADDRESS"],
                             HFBuildLabel=spec["label"], HFModelBaseURL=cfg["HF_MODEL_BASE_URL"]).items():
        require(info.get(field) == value, f"Unexpected {field}")
    require(info["HFWakeRelay"] in ("", cfg["HF_WAKE_RELAY"]), "Unexpected wake configuration")
    require([s for t in info["CFBundleURLTypes"] for s in t["CFBundleURLSchemes"]] == [spec["scheme"]],
            "Unexpected URL scheme")
    require(not set(info).intersection(("SUPublicEDKey", "SUFeedURL", "NSUbiquitousContainers")),
            "Unexpected preview capability")


def offline_gradle():
    # The wrapper can fetch a distribution before it processes --offline.
    properties = (ROOT / "apps/android/gradle/wrapper/gradle-wrapper.properties").read_text()
    version, = re.findall(r"/gradle-([0-9.]+)-bin\.zip$", properties, re.M)
    home = Path(os.environ.get("GRADLE_USER_HOME", Path.home() / ".gradle"))
    folder = home / "wrapper/dists" / f"gradle-{version}-bin"
    matches = list(folder.glob(f"*/gradle-{version}/bin/gradle"))
    require(len(matches) == 1, f"Prepare Gradle {version} with apps/android/gradlew first")
    return matches[0].resolve()


def build(platform, cfg, reuse, *, local=False):
    name = cfg["HF_CHANNEL"]
    env = {**os.environ, **cfg}
    if local:
        env.update(CARGO_NET_OFFLINE="true", RUSTUP_AUTO_INSTALL="0")
    dev = name == "development"
    if platform == "android":
        # A separate, increasing preview version code. A signer can reserve one explicitly.
        env.setdefault("HF_VERSION_CODE", str(int(time.time() // 60)))
        app = ROOT / "apps/android"
        gradle = ["./gradlew"]
        if local:
            env.setdefault("ANDROID_HOME", str(Path.home() / "Android/Sdk"))
            gradle = [offline_gradle(), "--offline", "--no-daemon", "-Pandroid.builder.sdkDownload=false",
                      "-Porg.gradle.java.installations.auto-download=false",
                      *(f"-P{k}={v}" for k, v in cfg.items())]
        if not reuse:
            subprocess.run(["scripts/build-core.sh"], cwd=app, env=env, check=True)
        mode = "debug" if dev else "release"
        subprocess.run([*gradle, ":app:assemble" + mode.title(), "-PskipCore"], cwd=app, env=env, check=True)
        apk, = (app / "app/build/outputs/apk" / mode).glob("*.apk")
        verify = ["scripts/verify-apk.sh", "--channel", name, "--version-code", env["HF_VERSION_CODE"]]
        if dev or apk.name == "app-release.apk":
            verify.append("--signed")
        subprocess.run([*verify, apk], cwd=app, env=env, check=True)
        return apk, env["HF_VERSION_CODE"]
    require(not reuse, "--reuse-core is Android only")
    subprocess.run(["apps/apple/build.sh", platform], cwd=ROOT, env=env, check=True)
    product = "Debug" if dev else "Release"
    product += {"macos": "", "ios": "-iphonesimulator", "iphone": "-iphoneos"}[platform]
    app = ROOT / "apps" / ("macos" if platform == "macos" else "ios")
    bundle = app / "build" / name / "Build/Products" / product / (load()[name]["displayName"] + ".app")
    plist = bundle / "Contents" if platform == "macos" else bundle
    info = plistlib.loads((plist / "Info.plist").read_bytes())
    apple_identity(info, cfg)
    require(info["HFWakeRelay"] == (cfg["HF_WAKE_RELAY"] if platform == "iphone" else ""),
            "Wrong wake destination for target")
    return bundle, info["CFBundleVersion"]


def revision():
    command = ["git", "-C", str(ROOT)]
    require(not subprocess.check_output([*command, "status", "--porcelain"]), "Archive needs a clean source checkout")
    return subprocess.check_output([*command, "rev-parse", "HEAD"], text=True).strip()


def check_records(folder, name, commit, run, attempt):
    expected = settings(name, {})
    for platform in ("ios", "macos", "android"):
        path = folder / f"{name}-{platform}-{attempt}" / "build.json"
        record = json.loads(path.read_text())
        for field, value in dict(channel=name, revision=commit, run=run, attempt=attempt, platform=platform,
                                 identity=load()[name], settings=expected).items():
            require(record.get(field) == value, f"Wrong {field} for {platform}")
        require(re.fullmatch("[0-9]{1,18}", record["build"]), f"Invalid {platform} build number")
        require(re.fullmatch("[0-9a-f]{64}", record["sha256"]), f"Invalid {platform} digest")
        expected_file = "app-release-unsigned.apk" if platform == "android" else load()[name]["displayName"] + ".app.zip"
        require(record["file"] == expected_file, f"Wrong artifact for {platform}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    records = sub.add_parser("check-records", help="CI only, verify one build record per test platform")
    records.add_argument("channel", choices=["staging"])
    records.add_argument("--folder", type=Path, required=True)
    for action in ("plan", "build"):
        p = sub.add_parser(action)
        p.add_argument("channel", choices=TEST_CHANNELS)
    p.add_argument("platform", choices=("android", "macos", "ios", "iphone"))
    p.add_argument("--local", action="store_true", help="Offline Dev build for the loopback launcher")
    p.add_argument("--reuse-core", action="store_true", help="Use the Android libraries built earlier in this job")
    p.add_argument("--archive", type=Path, help="Create a new local directory with a build and inspection receipt")
    args = parser.parse_args()
    if args.action == "check-records":
        check_records(args.folder, args.channel, os.environ["GITHUB_SHA"],
                      os.environ["GITHUB_RUN_ID"], os.environ["GITHUB_RUN_ATTEMPT"])
        print("Staging checks matched the revision and run on all three platforms.")
        return
    local = args.action == "build" and args.local
    if local:
        require(args.platform != "iphone" and not (args.reuse_core or args.archive),
                "Local previews build fresh for Android, iOS simulator or Mac")
    cfg = settings(args.channel, os.environ, local=local)
    metadata = dict(channel=args.channel, identity=load()[args.channel], settings=cfg)
    if args.action == "build":
        if args.archive:
            metadata.update(revision=revision(), platform=args.platform,
                            run=os.getenv("GITHUB_RUN_ID"), attempt=os.getenv("GITHUB_RUN_ATTEMPT"))
            require(not args.archive.exists(), "Choose an unused archive directory")
        artifact, number = build(args.platform, cfg, args.reuse_core, local=local)
        metadata["build"] = number
        if args.archive:
            require(metadata["revision"] == revision(), "Source changed during build")
            args.archive.mkdir(parents=True)
            dest = args.archive / (artifact.name + ".zip" if artifact.is_dir() else artifact.name)
            if artifact.is_dir():
                subprocess.run(["ditto", "-c", "-k", "--keepParent", artifact, dest], check=True)
            else:
                shutil.copyfile(artifact, dest)
            with dest.open("rb") as stream:
                metadata.update(file=dest.name, sha256=hashlib.file_digest(stream, "sha256").hexdigest())
            (args.archive / "build.json").write_text(json.dumps(metadata, indent=2) + "\n")
        else:
            print(artifact)
    print(json.dumps(metadata, indent=2))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, KeyError, OSError, subprocess.CalledProcessError) as error:
        sys.exit(f"Channel check failed: {error}")
