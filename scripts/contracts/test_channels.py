"""Build channels must not inherit another household's app identity or routes."""
from pathlib import Path
import copy
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path("scripts").resolve()))
import channel


class Environments(unittest.TestCase):
    def setUp(self):
        self.config = channel.load()
        self.spec = self.config["staging"]

    def test_production_identity_is_permanent(self):
        for name in self.config:
            for field in self.config[name]:
                other = "development" if name == "production" else "production"
                bad = copy.deepcopy(self.config)
                bad[name][field] = bad[other][field]
                with self.subTest(channel=name, field=field), self.assertRaises(ValueError):
                    channel.validate(bad)
        bad = copy.deepcopy(self.config)
        bad["production"]["applicationId"] += ".new"
        with self.assertRaises(ValueError):
            channel.validate(bad)

    def test_wrong_staging_resources(self):
        mailbox, wake = channel.worker_pair("staging")
        prod, prod_wake = channel.worker_pair("production")
        for path, source in (("r2_buckets", prod), ("analytics_engine_datasets", prod),
                             ("routes", prod), ("services", {"services": []})):
            with self.subTest(path=path), self.assertRaises(ValueError):
                channel.staging({**mailbox, path: source[path]}, wake, self.config)
        with self.assertRaises(ValueError):
            channel.staging(mailbox, {**wake, "vars": prod_wake["vars"]}, self.config)

    def test_staging_is_pinned_and_development_defaults_local(self):
        staging = channel.settings("staging", {})
        self.assertEqual(channel.settings("development", {})["HF_MAILBOX_ADDRESS"], "")
        for key in ("HF_MAILBOX_ADDRESS", "HF_WAKE_RELAY"):
            with self.assertRaises(ValueError):
                channel.settings("staging", {key: "https://other.invalid"})
            self.assertTrue(staging[key].startswith("https://"))
        with self.assertRaises(ValueError):
            channel.settings("development", {"HF_MAILBOX_ADDRESS": "https://external.invalid"})
        with self.assertRaises(ValueError):
            channel.settings("staging", {"HF_CHANNEL": "production"})

    def test_local_dev_needs_loopback_and_has_no_model_or_wake_origin(self):
        env = dict(HF_MAILBOX_ADDRESS="http://127.0.0.1:30000")
        cfg = channel.settings("development", env, local=True)
        self.assertEqual(cfg["HF_MAILBOX_ADDRESS"], env["HF_MAILBOX_ADDRESS"])
        self.assertEqual(cfg["HF_MODEL_BASE_URL"], "")
        self.assertEqual(cfg["HF_WAKE_RELAY"], "")
        for name in ("production", "staging"):
            with self.assertRaises(ValueError):
                channel.settings(name, {}, local=True)
        for bad in ({}, dict(HF_MAILBOX_ADDRESS="http://192.168.1.1"),
                    dict(env, HF_MODEL_BASE_URL="https://example.org"),
                    dict(env, ORG_GRADLE_PROJECT_HF_CHANNEL="staging")):
            with self.assertRaises(ValueError):
                channel.settings("development", bad, local=True)

    def test_local_android_build_pins_services_over_gradle_properties(self):
        cfg = channel.settings("development", dict(HF_MAILBOX_ADDRESS="http://127.0.0.1:30000"), local=True)
        with patch.object(channel, "offline_gradle", return_value="cached-gradle"), \
                patch("subprocess.run") as run, patch.object(Path, "glob", return_value=[Path("app-debug.apk")]):
            channel.build("android", cfg, False, local=True)
        core, gradle, verify = run.call_args_list
        self.assertEqual(core.args[0], ["scripts/build-core.sh"])
        self.assertEqual(gradle.args[0][:2], ["cached-gradle", "--offline"])
        self.assertIn(":app:assembleDebug", gradle.args[0])
        self.assertIn("ANDROID_HOME", gradle.kwargs["env"])
        self.assertEqual(gradle.kwargs["env"]["CARGO_NET_OFFLINE"], "true")
        for k, v in cfg.items():
            self.assertIn(f"-P{k}={v}", gradle.args[0])
        self.assertEqual(verify.args[0][:3], ["scripts/verify-apk.sh", "--channel", "development"])

    def test_substitution_stops_packaging(self):
        spec = self.spec
        cfg = channel.settings("staging", {})
        info = dict(CFBundleIdentifier=spec["applicationId"], CFBundleDisplayName=spec["displayName"],
                    HFChannel="staging", HFBuildLabel=spec["label"], HFMailboxAddress=cfg["HF_MAILBOX_ADDRESS"],
                    CFBundleURLTypes=[{"CFBundleURLSchemes": [spec["scheme"]]}], HFWakeRelay="", HFModelBaseURL=cfg["HF_MODEL_BASE_URL"])
        channel.apple_identity(info, cfg)
        for name, value in (("CFBundleIdentifier", "org.homefellow.app"), ("HFChannel", "development"),
                            ("HFMailboxAddress", "https://other.invalid"), ("HFWakeRelay", "https://other.invalid"),
                            ("CFBundleURLTypes", [{"CFBundleURLSchemes": ["homefellow"]}]),
                            ("SUPublicEDKey", "stable"), ("HFBuildLabel", ""), ("NSUbiquitousContainers", {"bad": {}})):
            with self.subTest(key=name), self.assertRaises(ValueError):
                channel.apple_identity({**info, name: value}, cfg)

    def test_staging_build_records_cannot_be_mixed(self):
        import tempfile
        import json
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            def check():
                channel.check_records(folder, "staging", "tested", "123", "2")
            with self.assertRaises(FileNotFoundError):
                check()
            for platform in ("macos", "ios", "android"):
                path = folder / f"staging-{platform}-2" / "build.json"
                path.parent.mkdir()
                filename = "app-release-unsigned.apk" if platform == "android" else "Homefellow Nightly.app.zip"
                record = dict(channel="staging", revision="tested", run="123", attempt="2", platform=platform,
                              identity=self.spec, settings=channel.settings("staging", {}), file=filename, build="12", sha256="f"*64)
                path.write_text(json.dumps(record))
            check()
            for field in ("run", "attempt", "file", "build", "channel", "platform", "settings", "revision", "sha256"):
                path.write_text(json.dumps({**record, field: "replaced"}))
                with self.subTest(field=field), self.assertRaises(ValueError):
                    check()

    def test_checkers_match_the_same_identifiers(self):
        import dataclasses
        import runpy
        apple = runpy.run_path("apps/apple/channel.py")["CHANNELS"]
        android = runpy.run_path("apps/android/scripts/verify-release.py")["CHANNELS"]
        self.assertEqual({name: dataclasses.asdict(value) for name, value in apple.items()}, self.config)
        fields = ("applicationId", "displayName", "scheme", "label")
        self.assertEqual(android, {name: tuple(value[k] for k in fields) for name, value in self.config.items()})

    def test_ambiguous_builds_are_rejected_before_compiling(self):
        with self.assertRaises(ValueError):
            channel.settings("production", {})
        for key in ("HF_MAILBOX_ADDRESS", "HF_CHANNEL", "HF_BUILD_LABEL", "HF_WAKE_RELAY", "HF_MODEL_BASE_URL"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                channel.settings("staging", {"ORG_GRADLE_PROJECT_" + key: "wrong"})
        self.assertEqual(channel.dev_address("http://localhost:9090"), "http://localhost:9090")
        for origin in ("https://localhost/path", "http://localhost:0", "http://localhost?arg=1",
                       "http://example.invalid", "https://test@localhost"):
            with self.subTest(origin=origin), self.assertRaises(ValueError):
                channel.dev_address(origin)
