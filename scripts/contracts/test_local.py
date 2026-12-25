"""Exercise the local launch protocol without Rust, SDKs or a browser build."""
import json
import os
from pathlib import Path
import select
import shutil
import socket
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path("scripts").resolve()))
import local

FIXTURE = """#!/usr/bin/env python3
import os, socket, sys, time
assert sys.argv[1].startswith('127.0.0.1:')
assert 'HF_MAILBOX_ADDRESS' not in os.environ
assert 'HF_ASK_GGUF' not in os.environ
with socket.socket() as server:
    server.bind(('127.0.0.1', int(sys.argv[1].split(':')[1])))
    server.listen()
    print('mailbox listening on 127.0.0.1:' + str(server.getsockname()[1]), flush=True)
    time.sleep(30)
"""


class Local(unittest.TestCase):
    def checkout(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name) / ("long name " * 12)
        (root / "scripts").mkdir(parents=True)
        for script in ("local.py", "channel.py"):
            shutil.copy(Path("scripts") / script, root / "scripts")
        wrapper = Path("apps/android/gradle/wrapper/gradle-wrapper.properties")
        (root / wrapper.parent).mkdir(parents=True)
        shutil.copy(wrapper, root / wrapper)
        box = root / "target/debug/homefellow-mailbox"
        box.parent.mkdir(parents=True)
        box.write_text(FIXTURE)
        box.chmod(0o700)
        return root

    def command(self, root, *args, **env):
        return subprocess.Popen([sys.executable, "-IB", "scripts/local.py", *args, "--json"],
                                env=dict(os.environ, HF_MAILBOX_ADDRESS="https://outside.invalid",
                                         HF_ASK_GGUF="unwanted", **env),
                                cwd=root, stdout=subprocess.PIPE, text=True)

    def result(self, root, *args, code=0, **env):
        with self.command(root, *args, **env) as process:
            try:
                data, _ = process.communicate(timeout=10)
            except subprocess.TimeoutExpired:
                self.stop_launcher(process)
                raise
            self.assertEqual(process.returncode, code, data)
            return json.loads(data)

    @staticmethod
    def stop_launcher(process):
        # Give the launcher a chance to stop its own services before forcing exit.
        if process.poll() is None:
            process.terminate()
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()

    def start(self, root):
        process = self.command(root, "up", "mailbox")

        def cleanup():
            self.stop_launcher(process)
            process.stdout.close()
        self.addCleanup(cleanup)
        self.assertTrue(select.select([process.stdout], [], [], 10)[0])
        ready = json.loads(process.stdout.readline())
        self.assertEqual(ready["status"], "Ready", ready)
        self.assertEqual(ready["state"], str(root.resolve() / ".homefellow"))
        return process, ready["port"]

    def test_checkout_ownership_restart_and_busy_port(self):
        a, b = self.checkout(), self.checkout()
        first, port = self.start(a)
        other, second = self.start(b)
        self.assertNotEqual(port, second)
        self.assertIn("busy", self.result(a, "up", "mailbox", code=1)["error"])
        self.assertEqual(self.result(a, "down")["status"], "Stopped")
        self.assertEqual(first.wait(timeout=5), 0)
        self.assertEqual(self.result(a, "down")["status"], "Already stopped")
        with socket.socket() as busy:
            busy.bind(("127.0.0.1", port))
            busy.listen()
            self.assertIn("Cannot start", self.result(a, "up", "mailbox", code=1)["error"])
        restarted, again = self.start(a)
        self.assertEqual(again, port)
        restarted.terminate()
        restarted.wait(timeout=5)
        self.assertIsNone(other.poll())
        with socket.create_connection(("127.0.0.1", second), timeout=2):
            pass

    def test_missing_tools_do_not_start_services(self):
        root = self.checkout()
        for profile, tool in (("browser", "Node 24"), ("ios", "xcodebuild"), ("macos", "xcodebuild")):
            data = self.result(root, "up", profile, code=1, PATH="")
            self.assertIn(tool, data["missing"])
        data = self.result(root, "up", "android", code=1, PATH="", ANDROID_HOME=str(root))
        self.assertIn("Android SDK Platform 37.2 (ANDROID_HOME)", data["missing"])
        self.assertFalse((root / ".homefellow").exists())

    def test_android_reports_missing_package_tools_before_building(self):
        root = self.checkout()
        tools = root / "build-tools/36.0.0"
        tools.mkdir(parents=True)
        for tool in ("aapt2", "apksigner", "zipalign"):
            (tools / tool).touch(mode=0o700)
        for tool in ("aapt2", "apksigner", "zipalign"):
            with self.subTest(tool=tool):
                (tools / tool).chmod(0o600)
                result = self.result(root, "up", "android", code=1, PATH="", ANDROID_HOME=str(root))
                self.assertIn("Android SDK Build-Tools: " + tool, result["missing"])
                self.assertFalse((root / ".homefellow").exists())
                (tools / tool).chmod(0o700)
        result = self.result(root, "doctor", "android", code=1, PATH="", ANDROID_HOME=str(root))
        self.assertFalse(any("Build-Tools" in name for name in result["missing"]))

    def test_wasi_sdk_needs_archiver_and_sysroot(self):
        root = self.checkout()
        (root / "bin").mkdir()
        (root / "bin/clang").touch(mode=0o700)
        result = self.result(root, "up", code=1, PATH="", WASI_SDK_PATH=str(root))
        self.assertIn("WASI SDK: bin/llvm-ar", result["missing"])
        self.assertIn("WASI SDK: share/wasi-sysroot", result["missing"])
        self.assertNotIn("WASI SDK: bin/clang", result["missing"])
        self.assertFalse((root / ".homefellow").exists())
        (root / "bin/llvm-ar").touch(mode=0o700)
        (root / "share/wasi-sysroot").mkdir(parents=True)
        result = self.result(root, "doctor", code=1, PATH="", WASI_SDK_PATH=str(root))
        self.assertFalse(any("WASI SDK" in name for name in result["missing"]))

    def test_native_entry_builds_only_dev_and_leaves_forwarding_manual(self):
        for profile in ("android", "ios", "macos"):
            env, report = {}, {}
            url = "http://127.0.0.1:40100"
            with patch.object(local, "task", return_value=0) as build:
                local.build_native(profile, env, url, report)
                build.assert_called_once_with(
                    [sys.executable, "-IB", "scripts/channel.py", "build", "development", profile, "--local"],
                    env, "build.log")
            self.assertEqual(env, dict(HF_CHANNEL="development", HF_MAILBOX_ADDRESS=url,
                                       HF_MODEL_BASE_URL="", HF_WAKE_RELAY=""))
            self.assertEqual("forward" in report, profile == "android")
            with patch.object(local, "task", return_value=1), self.assertRaisesRegex(RuntimeError, "Dev build"):
                local.build_native(profile, env, url, {})

    def test_cannot_redirect_checkout_state(self):
        a, b = self.checkout(), self.checkout()
        (a / ".homefellow").symlink_to(b)
        self.assertIn("private", self.result(a, "up", "mailbox", code=1)["error"])
        self.assertFalse((b / "lock").exists())
