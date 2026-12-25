"""Exercise path remapping through the command used by all client builds."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


class BuildPaths(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        home = self.home = Path(temp.name).resolve()
        self.script = home / "private checkout/scripts/build_paths.py"
        self.script.parent.mkdir(parents=True)
        shutil.copyfile("scripts/build_paths.py", self.script)
        self.env = dict(HOME=str(home), PATH=str(home), CARGO_TARGET_DIR=str(home / "private target"))

    def invoke(self, *args):
        return subprocess.run([sys.executable, "-IB", self.script, *args], env=self.env,
                              text=True, capture_output=True)

    def test_both_compilers_and_the_ndk_host(self):
        cargo = self.home / "cargo"
        cargo.write_text(f"#!{sys.executable}\nimport os, json\nprint(json.dumps(dict(os.environ)))\n")
        cargo.chmod(0o700)
        self.env.update(RUSTFLAGS="-C opt-level=s", CXXFLAGS="-g0")
        for command, prefix in [("build", ""), ("ndk", "TARGET_")]:
            with self.subTest(command=command):
                result = self.invoke("cargo", command, "build")
                self.assertEqual(result.returncode, 0, result.stderr)
                env = json.loads(result.stdout)
                flags = env["CARGO_ENCODED_RUSTFLAGS"].split("\x1f")
                self.assertEqual(flags[:2], ["-C", "opt-level=s"])
                self.assertIn(f"--remap-path-prefix={self.script.parents[1]}=/build/source", flags)
                self.assertIn("-ffile-prefix-map=", env[prefix + "CFLAGS"])
                self.assertIn("-ffile-prefix-map=", env[prefix + "CXXFLAGS"])
                self.assertTrue(env["CXXFLAGS"].startswith("-g0"))
                if prefix:
                    self.assertNotIn("CFLAGS", env)

    def test_worker_build_checks_the_distributed_outputs(self):
        tool = self.home / "worker-build"
        tool.write_text(f"#!{sys.executable}\n" + """
import os, sys
from pathlib import Path
assert sys.argv[1:] == ["--release", "-d", "build", "."]
assert "=/build/source" in os.environ["CARGO_ENCODED_RUSTFLAGS"]
out = Path("build")
out.mkdir(exist_ok=True)
for file in ("index.js", "index_bg.wasm"):
    (out / file).write_text(os.environ["HOME"] + "/" if file == os.environ["BAD"] else "mapped")
""")
        tool.chmod(0o700)
        for bad in ("", "index.js", "index_bg.wasm"):
            result = subprocess.run([sys.executable, "-IB", self.script, "worker"], cwd=self.home,
                                    env={**self.env, "BAD": bad}, text=True, capture_output=True)
            if bad:
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(bad + " contains a local build path", result.stderr)
            else:
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_same_worker_runtime_as_ci(self):
        def stub(path, output):
            path.write_text(f"#!/bin/sh\necho '{output}'\n")
            path.chmod(0o700)

        def run():
            return subprocess.run(
                [shutil.which("bash"), "-ec",
                 'source scripts/lib/worker-deploy.sh; check_worker_tools; wrangler --version'],
                env=self.env, text=True, capture_output=True,
            )

        (self.home / "awk").symlink_to(shutil.which("awk"))
        pin = Path("scripts/lib/worker-deploy.sh").read_text().split('WORKER_BUILD_VERSION="')[1].split('"')[0]
        stub(self.home / "worker-build", pin)
        expected = Path("scripts/lib/worker-deploy.sh").read_text().split('WRANGLER_VERSION="')[1].split('"')[0]
        stub(self.home / "wrangler", "other")
        self.assertIn("Need wrangler " + expected, run().stderr)
        stub(self.home / "wrangler", expected)
        self.assertEqual(run().stdout.splitlines()[-1], expected)
        stub(self.home / "worker-build", "worker-build other")
        self.assertIn("Need cargo install", run().stderr)

    def test_failure_is_redacted_even_with_a_partially_mapped_checkout(self):
        binary = self.home / "app.bin"
        for path in [self.home / "private", self.script, "/build/private checkout/file",
                     "/build/private target/lib.a"]:
            binary.write_bytes(b"\x00" + os.fsencode(path) + b"\x00")
            result = self.invoke("check", binary)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("app.bin contains a local build path", result.stderr)
            self.assertNotIn("private", result.stderr)
            self.assertNotIn(str(self.home), result.stderr)
        binary.write_bytes(b"/build/source/crates/ffi/src/lib.rs")
        self.assertEqual(self.invoke("check", binary).returncode, 0)
