"""Synthetic structural findings, no example identifiers in error output."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import hygiene


class Hygiene(unittest.TestCase):
    def test_local_worker_overrides_stay_private(self):
        for service in ("mailbox", "wake"):
            folder = "services/" + service + "/"
            override = folder + "wrangler.local.override.toml"
            with self.subTest(service=service):
                # Check the repository rules even on a machine with global ignores.
                ignored = subprocess.run(
                    ["git", "-c", "core.excludesFile=" + os.devnull, "check-ignore",
                     "--no-index", "-v", "--", override], capture_output=True, text=True,
                )
                self.assertEqual(ignored.returncode, 0, ignored.stderr)
                self.assertTrue(ignored.stdout.startswith(folder + ".gitignore:"))
                self.assertTrue(list(hygiene.problems([override], b"", [])))
                for file in ("wrangler.toml", "wrangler.local.toml", "wrangler.staging.toml"):
                    self.assertIsNone(hygiene.path_problem(folder + file))

    def test_deny_private_material_even_in_binary_files(self):
        refused = ("test.key", "keys/HOME.P12", "private/.env", "host/.env.dev",
                   ".dev.vars.demo", "keys/immich_api_key", "lib/x86_64/core.so",
                   "a/file.gguf", "s/train-private/sample", "a/b.pyc", "temp.apk",
                   ".homefellow/browser.port", "node_modules/pkg/index.js",
                   "household.sqlite", "a/copy.hfbackup")
        for name in refused:
            with self.subTest(name=name):
                self.assertTrue(list(hygiene.problems([name], b"x\0", [])))
        self.assertEqual([], list(hygiene.problems(["example.txt"], b"Riveras", [])))

    def test_checks_are_not_suppressed_on_the_checker_or_renames(self):
        mobile = next(iter(hygiene.BOUNDARY_FIXTURES))
        address = b"100." + b"99.0.0"
        self.assertFalse(list(hygiene.problems([mobile], address, [])))
        self.assertTrue(list(hygiene.problems([mobile, "notes.txt"], address, [])))
        for example in (b"NSBonjour" + b"Services",
                        b"-----BEGIN " + b"PRIVATE KEY-----", b"ghp_" + b"a" * 36):
            self.assertTrue(list(hygiene.problems(["scripts/check-contracts.sh"], example, [])))

    def test_private_terms_appear_only_as_line_numbers(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "patterns"
            path.write_text("# Example\nRiveras\nregex:S[ae]m\n")
            with patch.dict("os.environ", HOMEFELLOW_LEAK_PATTERNS=str(path)):
                self.assertEqual(list(hygiene.problems(["notes.txt"], b"Sam and the Riveras",
                                                        hygiene.denylist())),
                                 ["local denylist pattern #2", "local denylist pattern #3"])
                path.write_text("regex:(Riveras")
                with self.assertRaises(SystemExit) as seen:
                    hygiene.denylist()
                self.assertNotIn("Riveras", str(seen.exception))

    def test_history_keeps_all_names_and_rejects_missing_objects(self):
        raw = (b"01\0\n:000000 100644 00 aa A\0:sample\nfile\0"
               b"02\0\n:100644 000000 aa 00 D\0:sample\nfile\0"
               b":000000 100644 00 aa A\0sample.key\0")
        with patch.object(hygiene, "git", return_value=raw):
            found = hygiene.history_objects("02")
            self.assertEqual(found[b"aa"], {":sample\nfile", "sample.key"})
            self.assertEqual(set(found), {b"01", b"02", b"aa"})
        with patch.object(hygiene, "git", return_value=b"true"):
            with self.assertRaisesRegex(SystemExit, "Full history"):
                hygiene.history("HEAD", [])
        with patch.object(hygiene, "git", return_value=b"aa\n"):
            for data in (b"aa missing\n", b"aa blob 3\n"):
                with patch.object(hygiene.subprocess, "check_output", return_value=data):
                    with self.assertRaises(SystemExit):
                        hygiene.verify_coverage("02", found)
