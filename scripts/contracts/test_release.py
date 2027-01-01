"""Exercise release-only guards without a signer, network or build host."""
from pathlib import Path
import shutil
import base64
import io
import plistlib
import sys
import tarfile
from zipfile import ZipFile
import subprocess
import tempfile
import unittest
from unittest.mock import patch


sys.path.insert(0, str(Path("scripts/lib").resolve()))
import release_capabilities as apple
import release_packages as packages


class FullRun(unittest.TestCase):
    def test_a_partial_run_cannot_report_the_release_set(self):
        # Keep even a broken guard isolated from the real build tools.
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            script = root / "scripts/test.sh"
            script.parent.mkdir()
            shutil.copy("scripts/test.sh", script)
            for name in ("dirname", "date"):
                (root / name).symlink_to(shutil.which(name))
            base = dict(HOME=folder, PATH=folder, TMPDIR=folder)
            for limits, reason in [
                ({"RUNS": "1"}, "Unset RUNS"),
                ({"HOMEFELLOW_SEED": "1"}, "Unset HOMEFELLOW_SEED"),
                ({"HOMEFELLOW_ROUGH_RUNS": "0"}, "Unset HOMEFELLOW_ROUGH_RUNS"),
                ({"HF_GROCERY_CASES": "1"}, "Unset HF_GROCERY_CASES"),
                ({"HF_GROCERY_TRACE": ""}, "Unset HF_GROCERY_TRACE"),
                ({}, "Required check unavailable: shellcheck"),
            ]:
                with self.subTest(limits=limits):
                    result = subprocess.run(
                        [shutil.which("bash"), script, "full", "--require-all"], text=True,
                        capture_output=True, timeout=5, env={**base, **limits},
                    )
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn(reason, result.stderr)


def archive(files):
    out = io.BytesIO()
    with ZipFile(out, "w") as package:
        for key, value in files.items():
            package.writestr(key, plistlib.dumps(value) if isinstance(value, dict) else value)
    return out


class CandidateFiles(unittest.TestCase):
    @patch.dict("os.environ", HF_WAKE_RELAY="", HF_MAILBOX_ADDRESS="https://example.invalid")
    def test_apple_components_must_agree(self):
        phone = {}
        mac = {}
        phone_dir = "Payload/Homefellow.app/"
        share = phone_dir + "PlugIns/HomefellowShare.appex/"
        contents = "Homefellow.app/Contents/"
        feed = "https://example.invalid/appcast.xml"
        key = base64.b64encode(bytes(32)).decode()
        team = "ABCDE12345."
        for package, folder in [(phone, phone_dir), (phone, share), (mac, contents)]:
            desktop = package is mac
            extension = folder == share
            app = apple.SHARE_APP_ID if extension else apple.APP_ID
            executable = "HomefellowShare" if extension else "Homefellow"
            info = dict(CFBundleIdentifier=app, CFBundleExecutable=executable,
                        CFBundleSupportedPlatforms=["MacOSX" if desktop else "iPhoneOS"],
                        CFBundleVersion="3", CFBundleShortVersionString="1.0.0")
            ent = {"application-identifier": team + app, "aps-environment": "production",
                   "com.apple.security.application-groups": [apple.APP_GROUP]}
            if extension:
                info["NSExtension"] = {"NSExtensionPointIdentifier": "com.apple.share-services"}
            else:
                ent.update({"com.apple.developer.icloud-container-identifiers": [apple.ICLOUD_CONTAINER],
                            "com.apple.developer.icloud-services": ["CloudDocuments"]})
                info.update(HFBuildLabel="", HFMailboxAddress="https://example.invalid")
                info["NSUbiquitousContainers"] = {apple.ICLOUD_CONTAINER: {
                    "NSUbiquitousContainerName": "Homefellow", "NSUbiquitousContainerIsDocumentScopePublic": True}}
            config = "macos/Config" if desktop else "ios/ShareExtension" if extension else "ios/Config"
            manifest = Path("apps") / config / "PrivacyInfo.xcprivacy"
            package[folder + ("Resources/" if desktop else "") + manifest.name] = manifest.read_bytes()
            if desktop:
                info.update(SUFeedURL=feed, SUPublicEDKey=key)
                mac[contents + "Frameworks/Sparkle.framework/Versions/B/Sparkle"] = b"fixture"
            package[folder + "Info.plist"] = info
            package[folder + ("MacOS/" if desktop else "") + executable] = b"\xcf\xfa\xed\xfefixture"
            package[folder + "_CodeSignature/CodeResources"] = b"fixture"
            profile = "embedded.provisionprofile" if desktop else "embedded.mobileprovision"
            package[folder + profile] = apple._fake_profile(ent, platform="OSX" if desktop else "iOS")

        def check():
            packages.apple_packages(archive(phone), archive(mac), "1.0.0", (feed, key))

        check()
        with patch.dict("os.environ", HF_MAILBOX_ADDRESS="https://mailbox-staging.example.invalid"):
            for pair, prefix in [(phone, phone_dir), (mac, contents)]:
                pair[prefix + "Info.plist"]["HFMailboxAddress"] = "https://mailbox-staging.example.invalid"
            with self.assertRaises(ValueError):
                check()
            for pair, prefix in [(phone, phone_dir), (mac, contents)]:
                pair[prefix + "Info.plist"]["HFMailboxAddress"] = "https://example.invalid"
        for package, path in [(phone, share + "PrivacyInfo.xcprivacy"),
                              (phone, share + "HomefellowShare"), (phone, phone_dir + "PrivacyInfo.xcprivacy"),
                              (mac, contents + "embedded.provisionprofile"),
                              (mac, contents + "Frameworks/Sparkle.framework/Versions/B/Sparkle")]:
            value = package.pop(path)
            with self.subTest(omitted=path), self.assertRaises((ValueError, KeyError)):
                check()
            package[path] = value
        for package, folder, name, value in [
            (phone, share, "CFBundleVersion", "2"),
            (phone, phone_dir, "HFBuildLabel", "preview"),
            (mac, contents, "HFMailboxAddress", "https://unreviewed.invalid"),
            (phone, phone_dir, "CFBundleSupportedPlatforms", ["iPhoneSimulator"]),
            (mac, contents, "CFBundleShortVersionString", "0.1.0"),
            (mac, contents, "SUPublicEDKey", "different"),
        ]:
            info = package[folder + "Info.plist"]
            previous, info[name] = info[name], value
            with self.subTest(mismatch=name), self.assertRaises(ValueError):
                check()
            info[name] = previous

    def test_android_bundle_carries_the_same_program(self):
        apk = {"classes.dex": b"android", "assets/art.jpg": b"art", "lib/arm64-v8a/lib.so": b"library"}
        files = {"base/dex/classes.dex": apk["classes.dex"], "base/assets/art.jpg": apk["assets/art.jpg"],
                 "base/lib/arm64-v8a/lib.so": apk["lib/arm64-v8a/lib.so"],
                 "base/manifest/AndroidManifest.xml": b"manifest", "BundleConfig.pb": b"bundle"}
        packages.android_contents(archive(apk), archive(files))
        for name in ("base/dex/classes.dex", "base/assets/art.jpg", "base/lib/arm64-v8a/lib.so"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                packages.android_contents(archive(apk), archive({**files, name: b"stale"}))
        for output in ("jar is unsigned.", "jar verified.\nThis jar contains unsigned entries."):
            with patch("subprocess.check_output", return_value=output), self.assertRaises(ValueError):
                packages.signed_bundle("bundle.aab")

    def test_missing_packages_stop_before_inspection(self):
        for name in packages.PACKAGES:
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, "candidate packages"):
                packages.verify(dict.fromkeys(packages.PACKAGES - {name}), "1.0.0")

    def test_browser_source_wasm_and_files_are_independent(self):
        metadata = {"app": "bundle", "wasm": "compiled", "source": "source"}
        with patch("subprocess.check_output", return_value='{"app":"bundle","wasm":"compiled","source":"source"}'):
            packages.browser(Path("lab"), metadata)
            for name in metadata:
                with self.subTest(name=name), self.assertRaisesRegex(ValueError, "Browser files"):
                    packages.browser(Path("lab"), {**metadata, name: "stale"})

    def test_wrong_worker_loader_or_test_hooks(self):
        with tempfile.TemporaryDirectory() as folder:
            js = Path(folder) / "index.js"
            wasm = Path(folder) / "index_bg.wasm"
            wasm.write_bytes(b"fixture")
            exports = '["fetch","household_fetch","index_fetch"]'
            with patch("subprocess.check_output", return_value=exports), patch("subprocess.run"):
                js.write_bytes(b"index_bg.wasm export{x as Limit,y as Shard,z as Tally}")
                with self.assertRaisesRegex(ValueError, "loader"):
                    packages.worker("mailbox", wasm, js)
                js.write_bytes(b"index_bg.wasm export{x as Household,y as Index}")
                packages.worker("mailbox", wasm, js)
                wasm.write_bytes(b"hf-context")
                with self.assertRaisesRegex(ValueError, "hooks"):
                    packages.worker("mailbox", wasm, js)

    def test_node_package_matches_its_name(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "homefellow-node-1.0.0-linux-x86_64.tar.gz"
            with tarfile.open(path, "w:gz") as package:
                binary = bytearray(64)
                binary[:6] = b"\x7fELF\x02\x01"
                binary[18] = 62
                entry = tarfile.TarInfo("homefellow-node")
                entry.mode, entry.size = 0o755, len(binary)
                package.addfile(entry, io.BytesIO(binary))
            packages.node_package(path, "1.0.0")
            with self.assertRaisesRegex(ValueError, "version"):
                packages.node_package(path, "1.0.1")
            other = path.rename(path.with_name(path.name.replace("x86_64", "aarch64")))
            with self.assertRaisesRegex(ValueError, "architecture"):
                packages.node_package(other, "1.0.0")
