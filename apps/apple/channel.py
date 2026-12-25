"""Build isolated Apple previews from the same XcodeGen targets as production."""

from __future__ import annotations

import argparse
from dataclasses import dataclass
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[2]
DEVICE = ROOT / "tools/harness/device"
PUBLIC_MODELS = "https://releases.homefellow.org/models"


@dataclass(frozen=True)
class Identity:
    applicationId: str
    displayName: str
    scheme: str
    label: str


CHANNELS = {
    "development": Identity("org.homefellow.app.dev", "Homefellow Dev", "homefellow-dev", "dev"),
    "staging": Identity("org.homefellow.app.staging", "Homefellow Nightly", "homefellow-staging", "staging"),
    "production": Identity("org.homefellow.app", "Homefellow", "homefellow", ""),
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def staging_host(service):
    # Also used on Macs with Apple's Python 3.9 (before tomllib).
    config = ROOT / "services" / service / "wrangler.staging.toml"
    hosts = re.findall(r'^\s*\{\s*pattern\s*=\s*"([a-z0-9.-]+)"\s*,\s*custom_domain\s*=\s*true', config.read_text(), re.M)
    require(len(hosts) == 1, f"Expected one staging custom domain in {config}")
    return hosts[0]


def check_production(mailbox, info=None):
    require(os.environ.get("HF_CHANNEL", "production") == "production",
            "Only HF_CHANNEL=production can use a distribution script")
    require(os.environ.get("HF_BUILD_LABEL", "").lower() not in ("dev", "development", "nightly", "staging"),
            "Use apps/apple/build.sh for a test build")
    for service, value in [("mailbox", mailbox), ("wake", os.getenv("HF_WAKE_RELAY"))]:
        if value:
            require((urlsplit(value).hostname or "").rstrip(".") != staging_host(service),
                    f"Production cannot use the staging {service}")
    if info is not None:
        # Inspect the actual product before opening a signing identity. A local
        # Xcode override must not put a test service in a production package.
        check_identity(info, "production", mailbox, os.getenv("HF_WAKE_RELAY", ""),
                       os.getenv("HF_BUILD_LABEL", ""))


def check_identity(info, channel, mailbox, relay, label):
    identity = CHANNELS[channel]
    expected = dict(CFBundleIdentifier=identity.applicationId, CFBundleDisplayName=identity.displayName,
                    HFChannel=channel, HFBuildLabel=label, HFMailboxAddress=mailbox, HFWakeRelay=relay,
                    CFBundleURLTypes=[dict(CFBundleURLName=identity.applicationId, CFBundleURLSchemes=[identity.scheme])])
    for key, value in expected.items():
        require(info.get(key) == value, f"Unexpected {key} for {channel}")


def endpoint(channel, service, raw, *, harness=False):
    value = raw.removesuffix("/")
    if not value:
        require(channel == "development" or service == "wake", "Set HF_MAILBOX_ADDRESS for staging")
        return ""
    require(re.fullmatch(r"https?://[A-Za-z0-9.-]+(:[0-9]+)?", value), f"Expected a {service} origin")
    url = urlsplit(value)
    host = url.hostname
    require(host and not host.endswith(".") and len(value) <= 256 and url.port != 0, f"Invalid {service} origin")
    if channel == "staging":
        require(value == "https://" + staging_host(service), f"Expected the staging {service}")
    else:
        require(url.scheme == "https" or (service == "mailbox" and not harness),
                f"Expected an HTTPS {service}")
        # The older device harness also exercises the staging Worker under its .dev ID.
        if host == "homefellow.org" or host.endswith(".homefellow.org"):
            require(harness and host == staging_host(service), f"Use a test {service} in development")
    return value


def preview_spec(spec, channel, *, harness=False):
    """Use XcodeGen's resolved JSON so new shared sources and libraries also reach previews."""
    identity = CHANNELS[channel]
    require(channel != "production", "Refusing to build a preview with the production identity")
    target = spec["targets"]["Homefellow"]
    ios = target["platform"] == "iOS"
    spec["name"] = "Homefellow" if harness else "HomefellowPreview"
    spec["targets"] = {"Homefellow": target}
    spec["schemes"] = {"Homefellow": {"build": {"targets": {"Homefellow": "all"}}}}
    spec.pop("include", None)
    spec.pop("packages", None)
    # Never inherit a production mailbox, signing override or Sparkle key from Local.xcconfig.
    spec.pop("configFiles", None)
    target["dependencies"] = [d for d in target["dependencies"]
                              if d.get("target") != "HomefellowShare" and d.get("package") != "Sparkle"]
    settings = target["settings"]["base"]
    settings.update(PRODUCT_BUNDLE_IDENTIFIER=identity.applicationId,
                    PRODUCT_NAME="Homefellow" if harness and ios else identity.displayName,
                    PRODUCT_MODULE_NAME="Homefellow",
                    CODE_SIGN_ENTITLEMENTS=str(DEVICE / ("HomefellowDev.entitlements" if ios else "HomefellowMacDev.entitlements")),
                    HF_MODEL_BASE_URL=PUBLIC_MODELS)
    target["info"]["path"] = f"Generated/{channel}-Info.plist"
    info = target["info"]["properties"]
    for key in ("NSUbiquitousContainers", "SUFeedURL", "SUPublicEDKey", "SUEnableAutomaticChecks"):
        info.pop(key, None)
    info.update(CFBundleDisplayName=identity.displayName, HFChannel=channel,
                CFBundleURLTypes=[dict(CFBundleURLName=identity.applicationId, CFBundleURLSchemes=[identity.scheme])])
    if ios:
        info["HFKeychainAccessGroup"] = "$(AppIdentifierPrefix)$(PRODUCT_BUNDLE_IDENTIFIER)"
        info["BGTaskSchedulerPermittedIdentifiers"] = [identity.applicationId + ".refresh"]
    return spec


def generate(app, channel, *, harness=False):
    os.environ.pop("SDKROOT", None)
    dump = ["xcodegen", "dump", "-t", "json"]
    if harness and app.name == "ios":
        dump.extend(["--spec", DEVICE / "ios-project.yml", "--project-root", app])
    spec = json.loads(subprocess.check_output(dump, cwd=app))
    preview = preview_spec(spec, channel, harness=harness)
    subprocess.run(["swift", ROOT / "apps/apple/Badge.swift", channel,
                    app / "Generated/Assets.xcassets/AppIcon.appiconset"], check=True)
    path = app / "Generated" / f"{channel}-project.json"
    path.write_text(json.dumps(preview, indent=2))
    subprocess.run(["xcodegen", "generate", "--quiet", "--spec", path, "--project", app,
                    "--project-root", app], cwd=app, check=True)


def signing(identity, relay):
    # Use an existing, installed iPhone profile. Never ask Xcode to obtain or change one.
    path = os.getenv("HF_IOS_PROFILE")
    require(path, "Set HF_IOS_PROFILE to an installed development or Ad Hoc profile")
    profile = plistlib.loads(subprocess.check_output(["security", "cms", "-D", "-i", path]))
    ent = profile["Entitlements"]
    team, = profile["TeamIdentifier"]
    require("iOS" in profile["Platform"] and profile.get("ProvisionedDevices")
            and profile["ExpirationDate"] > datetime.now(timezone.utc).replace(tzinfo=None)
            and ent.get("application-identifier") == f"{team}.{identity.applicationId}",
            "Expected a current device profile for the selected bundle ID")
    push = ent.get("aps-environment") if relay else ""
    require(not relay or push in ("development", "production"), "Profile lacks push for HF_WAKE_RELAY")
    certificate = "Apple Development" if ent.get("get-task-allow") else "Apple Distribution"
    options = dict(DEVELOPMENT_TEAM=team, CODE_SIGN_IDENTITY=certificate,
                   PROVISIONING_PROFILE_SPECIFIER=profile["UUID"], HF_PUSH_ENVIRONMENT=push)
    if push:
        options["CODE_SIGN_ENTITLEMENTS"] = str(DEVICE / "HomefellowDevPush.entitlements")
    return options


def check_metadata(info, channel, platform, settings):
    identity = CHANNELS[channel]
    check_identity(info, channel, settings["HF_MAILBOX_ADDRESS"], settings["HF_WAKE_RELAY"], identity.label)
    expected = dict(CFBundleVersion=settings["CURRENT_PROJECT_VERSION"],
                    HFModelBaseURL=settings.get("HF_MODEL_BASE_URL", PUBLIC_MODELS))
    if platform != "macos":
        expected.update(BGTaskSchedulerPermittedIdentifiers=[identity.applicationId + ".refresh"],
                        HFPushEnvironment=settings.get("HF_PUSH_ENVIRONMENT", ""))
        if platform == "ios":
            require(info.get("HFKeychainAccessGroup", "").endswith("." + identity.applicationId),
                    "Unexpected simulator Keychain group")
        if platform == "iphone":
            expected["HFKeychainAccessGroup"] = settings["DEVELOPMENT_TEAM"] + "." + identity.applicationId
    for key, value in expected.items():
        require(info.get(key) == value, f"Unexpected {key} for {channel}")
    for key in ("NSUbiquitousContainers", "SUFeedURL", "SUPublicEDKey", "SUEnableAutomaticChecks"):
        require(key not in info, f"Unexpected {key} in preview")


def verify(bundle, channel, platform, settings, configuration):
    contents = bundle / "Contents" if platform == "macos" else bundle
    info = plistlib.loads((contents / "Info.plist").read_bytes())
    check_metadata(info, channel, platform, settings)
    require(not (contents / "PlugIns").exists() and not (contents / "Frameworks/Sparkle.framework").exists(),
            "Unexpected extension or updater")
    if configuration == "Release":
        binary = (contents / "MacOS" if platform == "macos" else contents) / info["CFBundleExecutable"]
        subprocess.run([sys.executable, ROOT / "scripts/build_paths.py", "check", binary], check=True)
        data = binary.read_bytes()
        require(b"KeychainStore" in data, "Expected Keychain storage")
        for word in (b"FileKeyStore", b"HFPreview", b"HFSeedMailbox", b"HFPlace", b"HFResetHousehold", b"HFJoinInvite"):
            require(word not in data, f"Found {word!r} in Release")
    subprocess.run(["codesign", "--verify", "--deep", "--strict", bundle], check=True)
    raw = subprocess.check_output(["codesign", "-d", "--entitlements", "-", "--xml", bundle])
    ent = plistlib.loads(raw)
    require(not any(any(k in name for k in ("icloud", "ubiquity", "associated-domains", "application-groups"))
                    for name in ent), "Unexpected shared capabilities")
    if platform != "iphone":
        require("aps-environment" not in ent and "com.apple.developer.aps-environment" not in ent,
                "Unexpected push entitlement")
    if platform == "iphone":
        group = info["HFKeychainAccessGroup"]
        embedded = plistlib.loads(subprocess.check_output(["security", "cms", "-D", "-i", bundle / "embedded.mobileprovision"]))
        require(embedded["UUID"] == settings["PROVISIONING_PROFILE_SPECIFIER"]
                and ent.get("application-identifier") == group and ent.get("keychain-access-groups") == [group]
                and ent.get("aps-environment", "") == settings["HF_PUSH_ENVIRONMENT"],
                "Unexpected iPhone signature or profile")


def build(platform):
    # Apple's Python launcher may have selected the Command Line Tools Mac SDK.
    os.environ.pop("SDKROOT", None)
    channel = os.getenv("HF_CHANNEL")
    require(channel in ("development", "staging"), "Set HF_CHANNEL=development or staging for a preview")
    identity = CHANNELS[channel]
    configuration = "Debug" if channel == "development" else "Release"
    mac = platform == "macos"
    app = ROOT / "apps" / ("macos" if mac else "ios")
    number = os.getenv("HF_DEVICE_BUILD_NUMBER") or datetime.now(timezone.utc).strftime("%Y%m%d%H%M")
    require(re.fullmatch(r"[0-9]{1,18}", number), "Expected digits in HF_DEVICE_BUILD_NUMBER")
    require(not os.getenv("XCODE_XCCONFIG_FILE"), "Clear XCODE_XCCONFIG_FILE for preview builds")
    mailbox = endpoint(channel, "mailbox", os.getenv("HF_MAILBOX_ADDRESS", ""))
    relay = endpoint(channel, "wake", os.getenv("HF_WAKE_RELAY", ""))
    settings = dict(CURRENT_PROJECT_VERSION=number, HF_MAILBOX_ADDRESS=mailbox, HF_BUILD_LABEL=identity.label,
                    HF_WAKE_RELAY=relay if platform == "iphone" else "", COMPILER_INDEX_STORE_ENABLE="NO")
    if "HF_MODEL_BASE_URL" in os.environ:
        model = os.environ["HF_MODEL_BASE_URL"]
        require(not model or re.fullmatch(r"https://[A-Za-z0-9.-]+(:[0-9]+)?(/[A-Za-z0-9._~/-]*)?", model),
                "Expected an HTTPS model folder")
        settings["HF_MODEL_BASE_URL"] = model
    if platform == "iphone":
        settings.update(signing(identity, relay))
    elif mac:
        settings.update(CODE_SIGN_INJECT_BASE_ENTITLEMENTS="NO")
        if os.getenv("HF_MAC_SIGN_IDENTITY"):
            settings["CODE_SIGN_IDENTITY"] = os.environ["HF_MAC_SIGN_IDENTITY"]
    target, destination, suffix = {
        "macos": ([], "platform=macOS", ""),
        "ios": (["aarch64-apple-ios-sim"], "generic/platform=iOS Simulator", "-iphonesimulator"),
        "iphone": (["aarch64-apple-ios"], "generic/platform=iOS", "-iphoneos"),
    }[platform]
    subprocess.run(["sh", app / "scripts/build-ffi.sh", *target], check=True)
    generate(app, channel)
    derived = app / "build" / channel
    bundle = derived / "Build/Products" / (configuration + suffix) / (identity.displayName + ".app")
    subprocess.run(["xcodebuild", "-quiet", "-project", app / "HomefellowPreview.xcodeproj",
                    "-scheme", "Homefellow", "-configuration", configuration, "-destination", destination,
                    "-derivedDataPath", derived, *(f"{k}={v}" for k, v in settings.items()), "build"], cwd=app, check=True)
    verify(bundle, channel, platform, settings, configuration)
    print(f"Built and checked {bundle}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("build").add_argument("platform", choices=["ios", "iphone", "macos"])
    commands.add_parser("device-project").add_argument("app", choices=["ios", "macos"])
    production = commands.add_parser("production")
    production.add_argument("mailbox")
    production.add_argument("plist", type=Path, nargs="?")
    args = parser.parse_args()
    if args.command == "production":
        check_production(args.mailbox, plistlib.loads(args.plist.read_bytes()) if args.plist else None)
    elif args.command == "device-project":
        require(os.getenv("HF_CHANNEL", "development") == "development",
                "device.py only builds the development ID")
        endpoint("development", "mailbox", os.environ["HF_MAILBOX_ADDRESS"], harness=True)
        endpoint("development", "wake", os.getenv("HF_WAKE_RELAY", ""), harness=True)
        generate(ROOT / "apps" / args.app, "development", harness=True)
    else:
        build(args.platform)


if __name__ == "__main__":
    try:
        main()
    except (ValueError, subprocess.CalledProcessError) as exc:
        sys.exit(str(exc))
