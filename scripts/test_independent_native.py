"""Exercise the disposable native source patch without SDKs, signing or network access."""

import json
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parent))
import independent_native as native

LINKS = native.ROOT / "services/links/example.json"
SERVICES = native.ROOT / "apps/apple/independent.example.json"
GRADLE = "apps/android/app/build.gradle.kts"
CHANNEL = "apps/apple/Sources/Values/AppleChannel.swift"
IOS = "apps/ios/Config/Homefellow.entitlements"
MAC = "apps/macos/Config/HomefellowMac.entitlements"


class IndependentTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.links = json.loads(LINKS.read_text())
        self.services = json.loads(SERVICES.read_text())

    def settings(self, *, links=None, services=None):
        first, second = self.root / "links.json", self.root / "services.json"
        first.write_text(json.dumps(self.links if links is None else links))
        second.write_text(json.dumps(self.services if services is None else services))
        return native.read_settings(first, second)

    def test_cli_patch_is_reproducible_and_applies_to_clean_files(self):
        original = native.overlay(self.settings())
        for name in original:
            target = self.root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes((native.ROOT / name).read_bytes())
        output = self.root / "operator.patch"
        command = [sys.executable, "-IB", native.__file__, LINKS, SERVICES, "--output", output]
        subprocess.run(command, check=True)
        self.assertEqual(output.read_text(), native.patch(original))
        self.assertNotEqual(subprocess.run(command, capture_output=True).returncode, 0)
        subprocess.run(["git", "apply", "--whitespace=error", output], cwd=self.root, check=True)
        for name, expected in original.items():
            self.assertEqual((self.root / name).read_text(), expected)
        self.assertIn("independent: IndependentBuild? = null", native.read(GRADLE))
        self.assertIn("build: Independent? = nil", native.read(CHANNEL))

    def test_shared_profile_without_optional_services(self):
        files = native.overlay(self.settings())
        team, bundle = self.links["appleAppIds"][0].split(".", 1)
        host, scheme = self.links["host"], self.links["scheme"]
        for platform, name in (("ios", IOS), ("macos", MAC)):
            spec = files[f"apps/{platform}/project.yml"]
            self.assertIn(f'DEVELOPMENT_TEAM: "{team}"', spec)
            self.assertIn(f"PRODUCT_BUNDLE_IDENTIFIER: {bundle}\n", spec)
            self.assertIn(f'CFBundleURLSchemes: ["{scheme}"]', spec)
            self.assertIn(f'HFMailboxAddress: "{self.services["mailbox"]}"', spec)
            self.assertIn('HFModelBaseURL: ""', spec)
            self.assertIn('HFWakeRelay: ""', spec)
            self.assertNotIn("org.homefellow.app", spec)
            self.assertNotIn("Sparkle", spec)
            self.assertNotIn("SUFeedURL", spec)
            self.assertNotIn("Local.xcconfig", files[f"apps/{platform}/Config/Homefellow.xcconfig"])
            ent = plistlib.loads(files[name].encode())
            self.assertEqual(ent["com.apple.developer.associated-domains"], ["applinks:" + host])
            self.assertNotIn("aps-environment", ent)
        for name in (IOS, "apps/ios/ShareExtension/ShareExtension.entitlements"):
            ent = plistlib.loads(files[name].encode())
            self.assertEqual(ent["keychain-access-groups"], ["$(AppIdentifierPrefix)" + bundle])
            self.assertEqual(ent["com.apple.security.application-groups"], ["group." + bundle])
        self.assertIn(f'packageName = "{self.links["androidPackage"]}"', files[GRADLE])
        self.assertIn("if (development || independent != null) null", files[GRADLE])
        self.assertIn("independent == null || channel == null", files[GRADLE])
        self.assertIn('models = ""', files[GRADLE])
        self.assertIn(f'bundleID: "{bundle}"', files[CHANNEL])
        for name in (GRADLE, CHANNEL):
            for value in (host, scheme, self.services["mailbox"], "none"):
                self.assertIn('"' + value + '"', files[name])
        doc = ET.fromstring(files["apps/android/app/src/publicLinks/AndroidManifest.xml"])
        attrs = "{http://schemas.android.com/apk/res/android}"
        data = doc.findall(".//data")
        self.assertEqual(data[0].get(attrs + "host"), "${inviteHost}")
        self.assertEqual([d.get(attrs + "path") for d in data], ["/join", "/join/"])
        for catalog in ("models", "voice_models"):
            self.assertNotIn('"url"', files[f"assets/lists/{catalog}.json"])

    def test_nondefault_profile_pins_all_endpoints_and_preserves_integrity(self):
        base = "https://mirror.example.org:8443/model-files"
        relay = "https://near.example.org"
        wake = dict(origin="https://wake.example.org", environment="development")
        services = dict(self.services, models=base, relay=relay, wake=wake)
        profile = dict(self.links, host="other.example.org", scheme="riveras-lab",
                       appleAppIds=["ABCDE12345.org.example.lab"], androidPackage="org.example.tablet")
        files = native.overlay(self.settings(links=profile, services=services))
        for name in (CHANNEL, GRADLE):
            for value in (profile["host"], profile["scheme"], relay):
                self.assertIn('"' + value + '"', files[name])
        self.assertIn('packageName = "org.example.tablet"', files[GRADLE])
        self.assertIn(f'models = "{base}"', files[GRADLE])
        self.assertIn('HFWakeRelay: "https://wake.example.org"', files["apps/ios/project.yml"])
        self.assertIn('HFPushEnvironment: "development"', files["apps/ios/project.yml"])
        self.assertIn('HFWakeRelay: ""', files["apps/macos/project.yml"])
        self.assertEqual(plistlib.loads(files[IOS].encode())["aps-environment"], "development")
        for catalog in ("models", "voice_models"):
            path = f"assets/lists/{catalog}.json"
            before = json.loads(native.read(path))
            for model in before["models"]:
                model.pop("url", None)
                if catalog == "voice_models":
                    model["url"] = base + "/" + model["file"]
            self.assertEqual(json.loads(files[path]), before)

    def test_rejects_official_or_ambiguous_identity(self):
        for override in (
            dict(host="homefellow.org"), dict(host="join.homefellow.org"), dict(host="join.example.org."),
            dict(host="*.example.org"), dict(host="join.example.org:443"), dict(host="join.example.org/path"),
            dict(scheme="homefellow"), dict(scheme="homefellow-dev"), dict(scheme="https"),
            dict(scheme='riveras"'), dict(androidPackage="org.homefellow.app.staging"),
            dict(appleAppIds=["ABCDE12345.org.homefellow.app"]), dict(androidFingerprints=["abc"]),
            dict(appleAppIds=["ABCDE12345.0.1"]), dict(androidPackage="org.homefellow"),
            dict(appleAppIds=["ABCDE12345.org.example.one", "ABCDE12345.org.example.two"]),
        ):
            with self.subTest(override=override), self.assertRaises(ValueError):
                self.settings(links=dict(self.links, **override))

    def test_rejects_implicit_defaults_and_invalid_destinations(self):
        for field in self.services:
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.settings(services={k: v for k, v in self.services.items() if k != field})
        for override in (
            dict(mailbox=None), dict(relay=""), dict(models=False), dict(wake={}), dict(autoUpdate=True),
            dict(mailbox="https://mail.example.org/v1"), dict(models="https://mirror.example.org/../files"),
            dict(wake=dict(origin=self.services["mailbox"] + ":443", environment="production")),
            dict(wake=dict(origin="https://wake.example.org", environment="debug")),
        ):
            with self.subTest(override=override), self.assertRaises(ValueError):
                self.settings(services=dict(self.services, **override))
        for value in ("http://mail.example.org", "https://mail.example.org/", "https://mail.example.org:65536",
                      "https://wake.homefellow.org", "https://sam@mail.example.org", "https://mail.example.org.",
                      "https://mail.example.org?x", "https://mail.example.org#x", 'https://mail.example.org/"',
                      "https://mail.example.org/$(SETTING)", "https://mail.example.org/\n"):
            for field in self.services:
                entered = dict(origin=value, environment="development") if field == "wake" else value
                with self.subTest(field=field, value=value), self.assertRaises(ValueError):
                    self.settings(services=dict(self.services, **{field: entered}))
        duplicate = self.root / "repeated.json"
        duplicate.write_text('{"mailbox":null,' + SERVICES.read_text()[1:])
        with self.assertRaises(ValueError):
            native.read_settings(LINKS, duplicate)


if __name__ == "__main__":
    unittest.main()
