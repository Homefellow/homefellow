"""Run the simulator Release checks without Xcode or signing."""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


CHECK = Path("apps/ios/scripts/check-release.sh").resolve()
MARKERS = (
    "HFPreview", "HFDemoFamily", "HFSeedMailbox", "HFPlace", "HFDemoEvents",
    "HFJoinInvite", "HFWriteInvite", "HFResetHousehold",
    "At the largest text size", "setting the Riveras up",
)


class SimulatorRelease(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name).resolve()
        self.debug = self.root / "Test products/Homefellow.app"
        self.release = self.root / "Separate release/Homefellow.app"
        for bundle in (self.debug, self.release):
            bundle.mkdir(parents=True)
            (bundle / "Homefellow").write_bytes(b"\0KeychainStore\0")
        self.dylib = self.debug / "Homefellow.debug.dylib"
        self.dylib.write_bytes(b"\xff\0" + "\0".join(MARKERS).encode())

    def check(self):
        return subprocess.run(
            ["sh", CHECK, self.debug.relative_to(self.root), self.release],
            cwd=self.root, env={**os.environ, "HOME": str(self.root)},
            capture_output=True, text=True,
        )

    def test_separate_build_products_and_binary_markers_in_an_extension(self):
        (self.release / "empty").touch()
        (self.release / "internal link").symlink_to("Homefellow")
        result = self.check()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("checked: the release build holds no debug-only switches", result.stdout)
        extension = self.release / "PlugIns/Share.appex/Share"
        extension.parent.mkdir(parents=True)
        for word in MARKERS:
            with self.subTest(word=word):
                extension.write_bytes(b"\xff\0" + word.encode() + b"\0")
                result = self.check()
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(f'the release build holds "{word}"', result.stderr)

    def test_hosted_tests_cannot_supply_a_missing_debug_control(self):
        tests = self.debug / "PlugIns/HomefellowTests.xctest"
        tests.mkdir(parents=True)
        (tests / "Tests").write_bytes(self.dylib.read_bytes())
        self.dylib.write_text("\0".join(MARKERS[:-1]))
        result = self.check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(f'the debug build lacks "{MARKERS[-1]}"', result.stderr)

    def test_local_compiler_path_in_release(self):
        (self.release / "Homefellow").write_bytes(os.fsencode(self.root / "private/source.rs"))
        result = self.check()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("contains a local build path", result.stderr)
        self.assertNotIn(str(self.root), result.stderr)

    def test_incomplete_products_fail_closed(self):
        link = self.release / "missing resource"
        link.symlink_to("missing")
        self.assertNotEqual(self.check().returncode, 0)
        link.unlink()
        link.symlink_to(self.debug / "Homefellow")
        self.assertNotEqual(self.check().returncode, 0)
        link.unlink()
        for bundle in (self.debug, self.release):
            with self.subTest(bundle=bundle):
                executable = bundle / "Homefellow"
                executable.unlink()
                self.assertNotEqual(self.check().returncode, 0)
                executable.write_bytes(b"stub")
