"""No Xcode, provisioning profiles, network or household required."""

import os
import plistlib
import sys
import unittest
from unittest.mock import patch
from datetime import datetime, timedelta
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import channel


class ChannelTests(unittest.TestCase):
    def test_no_accidental_production_build(self):
        with patch.dict(os.environ, {}, clear=True):
            for name in ("production", "", "nightly"):
                os.environ["HF_CHANNEL"] = name
                with self.assertRaises(ValueError):
                    channel.build("ios")
            for name in ("development", "staging", ""):
                os.environ["HF_CHANNEL"] = name
                with self.assertRaises(ValueError):
                    channel.check_production("https://riveras.example.org")
            os.environ["HF_CHANNEL"] = "production"
            origin = "https://riveras.example.org"
            app = dict(CFBundleIdentifier="org.homefellow.app", CFBundleDisplayName="Homefellow",
                       HFChannel="production", HFBuildLabel="", HFMailboxAddress=origin, HFWakeRelay="",
                       CFBundleURLTypes=[dict(CFBundleURLName="org.homefellow.app", CFBundleURLSchemes=["homefellow"])])
            channel.check_production(origin, app)
            for key, bad in [("HFChannel", "staging"), ("HFMailboxAddress", "https://other.example.org"),
                             ("CFBundleURLTypes", []), ("HFWakeRelay", origin), ("HFBuildLabel", "dev")]:
                with self.assertRaises(ValueError):
                    channel.check_production(origin, dict(app, **{key: bad}))
            with self.assertRaises(ValueError):
                channel.check_production("https://" + channel.staging_host("mailbox").upper() + ".:443/")
            os.environ["HF_WAKE_RELAY"] = "https://" + channel.staging_host("wake")
            with self.assertRaises(ValueError):
                channel.check_production(origin)

    def test_origins(self):
        for service in ("mailbox", "wake"):
            origin = "https://" + channel.staging_host(service)
            self.assertEqual(channel.endpoint("staging", service, origin + "/"), origin)
            self.assertEqual(channel.endpoint("development", service, origin, harness=True), origin)
            for invalid in [origin + ".example.org", origin + ":1234", origin + "/api", origin.replace("https:", "http:")]:
                with self.assertRaises(ValueError):
                    channel.endpoint("staging", service, invalid)
            production = f"https://{service}.homefellow.org"
            for name in ("development", "staging"):
                with self.assertRaises(ValueError):
                    channel.endpoint(name, service, production)
            with self.assertRaises(ValueError):
                channel.endpoint("development", service, origin)
        with self.assertRaises(ValueError):
            channel.endpoint("staging", "mailbox", "")
        self.assertEqual(channel.endpoint("development", "mailbox", ""), "")
        local = "http://localhost:8080"
        self.assertEqual(channel.endpoint("development", "mailbox", local), local)

    def test_preview_spec_and_built_values(self):
        for name in ("development", "staging"):
            for platform in ("ios", "macos"):
                identity = channel.CHANNELS[name]
                spec = {
                    "configFiles": {"Release": "production.xcconfig"},
                    "packages": {"Sparkle": {}},
                    "targets": {"HomefellowShare": {}, "Homefellow": {
                        "platform": "iOS" if platform == "ios" else "macOS",
                        "info": {"properties": {"NSUbiquitousContainers": {}, "SUFeedURL": "production",
                                                "SUPublicEDKey": "stable", "SUEnableAutomaticChecks": True}},
                        "dependencies": [{"target": "HomefellowShare"}, {"package": "Sparkle"}, {"framework": "FFI"}],
                        "settings": {"base": {}},
                    }},
                }
                preview = channel.preview_spec(spec, name)
                self.assertNotIn("configFiles", preview)
                self.assertNotIn("packages", preview)
                self.assertEqual(list(preview["targets"]), ["Homefellow"])
                app = preview["targets"]["Homefellow"]
                self.assertEqual(app["dependencies"], [{"framework": "FFI"}])
                base = app["settings"]["base"]
                self.assertEqual(base["PRODUCT_NAME"], identity.displayName)
                settings = dict(HF_MAILBOX_ADDRESS="https://riveras.example.org", HF_WAKE_RELAY="", CURRENT_PROJECT_VERSION="2")
                info = dict(app["info"]["properties"], CFBundleIdentifier=base["PRODUCT_BUNDLE_IDENTIFIER"],
                            CFBundleVersion="2", HFMailboxAddress=settings["HF_MAILBOX_ADDRESS"],
                            HFBuildLabel=identity.label, HFWakeRelay="", HFPushEnvironment="",
                            HFKeychainAccessGroup="TEAM." + identity.applicationId, HFModelBaseURL=channel.PUBLIC_MODELS)
                channel.check_metadata(info, name, platform, settings)
                for key, bad in [("CFBundleIdentifier", "org.homefellow.app"), ("HFChannel", "production"),
                                 ("CFBundleURLTypes", []), ("HFModelBaseURL", ""), ("SUFeedURL", "stable"), ("NSUbiquitousContainers", {})]:
                    with self.assertRaises(ValueError):
                        channel.check_metadata(dict(info, **{key: bad}), name, platform, settings)

    def test_existing_profile_authorizes_exact_id_and_push(self):
        identity = channel.CHANNELS["staging"]
        ent = {"application-identifier": "ABCDE12345." + identity.applicationId}
        profile = dict(Entitlements=ent, Platform=["iOS"], TeamIdentifier=["ABCDE12345"], UUID="fixture",
                       ExpirationDate=datetime.now() + timedelta(days=30), ProvisionedDevices=["test"])
        with patch.dict(os.environ, HF_IOS_PROFILE="fixture"), patch.object(channel.subprocess, "check_output") as read:
            read.return_value = plistlib.dumps(profile)
            with self.assertRaises(ValueError):
                channel.signing(channel.CHANNELS["development"], "")
            with self.assertRaises(ValueError):
                channel.signing(identity, "https://wake.example.org")
            self.assertEqual(channel.signing(identity, "")["HF_PUSH_ENVIRONMENT"], "")
            for push in ("production", "development"):
                ent["aps-environment"] = push
                ent["get-task-allow"] = push == "development"
                read.return_value = plistlib.dumps(profile)
                settings = channel.signing(identity, "https://wake.example.org")
                self.assertEqual(settings["HF_PUSH_ENVIRONMENT"], push)
                self.assertEqual(settings["CODE_SIGN_IDENTITY"], "Apple Development" if push == "development" else "Apple Distribution")
