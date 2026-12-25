"""One shared Swift source set, checked independently of either app's router."""
import os
from pathlib import Path
import re
import runpy
import shutil
import tempfile
import unittest
from unittest.mock import patch

import ci
from clients import swift_view_bypass

APPLE = Path("apps/apple")
SOURCES = APPLE / "Sources"


def accepts(layer, source):
    allowed = {
        "Values": {"Foundation"},
        "Maintenance": {"Foundation", "Observation"},
        "Controls": {"Foundation", "SwiftUI"},
    }[layer]
    imports = set(re.findall(r"\bimport\s+(\w+)", source))
    if imports - allowed or re.search(
            r"\b(Router|MacRouter|MacWindow|PreviewRunner|UIApplication|NSApplication|KeychainStore|UIKit|AppKit)\b",
            source):
        return False
    if layer == "Values" and re.search(r"\b(HomeStore|Core|CoreRequest|Task|Command|Observable)\b", source):
        return False
    return layer != "Controls" or not swift_view_bypass(source)


class AppleMirror(unittest.TestCase):
    def setUp(self):
        self.sync = runpy.run_path("tools/harness/apple_sync.py")

    def test_dedicated_directory_and_content_comparison(self):
        with patch("subprocess.run") as run:
            for directory in ("", ".", "..", "../other", "build/..", "/", "/absolute", "./-help"):
                with self.assertRaises(ValueError):
                    self.sync["mirror"]("builder", directory)
            run.assert_not_called()
            self.sync["mirror"]("builder", "build/test")
            args = run.call_args.args[0]
            self.assertEqual(args[:5], ["rsync", "-rlp", "--checksum", "--delete", "--exclude-from"])
            self.assertEqual(args[-1], "builder:build/test/")

    def test_only_changed_sources_get_new_times(self):
        if not shutil.which("rsync"):
            self.skipTest("Live mirror exercise requires rsync on the Apple build driver")
        with tempfile.TemporaryDirectory() as tmp:
            root, dest = Path(tmp) / "source", Path(tmp) / "build"
            root.mkdir()
            dest.mkdir()
            source, mirror = root / "Who.swift", dest / "Who.swift"
            source.write_text('let name = "Sam"')
            mirror.write_text('let name = "Joe"')
            unchanged = dest / "main.rs"
            unchanged.write_text("fn main() {}")
            shutil.copyfile(unchanged, root / unchanged.name)
            stamp = 1_700_000_000
            for path in (source, mirror, unchanged):
                os.utime(path, (stamp, stamp))
            (dest / "stale.swift").touch()
            (root / ".env").write_text("example")
            (root / ".homefellow").mkdir()
            (root / ".homefellow/mail.sqlite").write_text("fixture")
            (dest / ".env").write_text("local")
            cache = dest / "target" / "retained"
            cache.parent.mkdir()
            cache.touch()

            self.sync["copy_sources"](root, f"{dest}/")

            self.assertEqual(mirror.read_bytes(), source.read_bytes())
            self.assertGreater(mirror.stat().st_mtime, stamp)
            self.assertEqual(unchanged.stat().st_mtime, stamp)
            self.assertFalse((dest / "stale.swift").exists())
            self.assertEqual((dest / ".env").read_text(), "local")
            self.assertFalse((dest / ".homefellow").exists())
            self.assertTrue(cache.exists())


class SharedApple(unittest.TestCase):
    def test_single_source_set_and_job_selection(self):
        for project in ["ios", "macos"]:
            text = Path(f"apps/{project}/project.yml").read_text()
            self.assertEqual(re.findall(r"^ +\- path: (\.\./apple/.*)$", text, re.M), ["../apple/Sources"])
        for name in ["Values/ServiceForm", "Maintenance/VisitEditor", "Controls/ServicePresentation",
                     "Values/PhotoFraming", "Controls/PhotoFramingControls", "Controls/BoardFade"]:
            self.assertTrue((SOURCES / f"{name}.swift").exists())
        for path in [*SOURCES.rglob("*.swift"), SOURCES / "Values/Future.swift", APPLE / "Package.swift"]:
            self.assertTrue({"ios", "macos"} <= ci.consumers(path.as_posix()), path)

    def test_direction(self):
        for path in SOURCES.rglob("*.swift"):
            self.assertTrue(accepts(path.relative_to(SOURCES).parts[0], path.read_text()), path)
        self.assertFalse(accepts("Maintenance", "let app: MacRouter"))
        self.assertFalse(accepts("Values", "@preconcurrency import SwiftUI"))
        self.assertFalse(accepts("Values", "let store: HomeStore"))
        self.assertFalse(accepts("Controls", "let loader: PreviewRunner"))
