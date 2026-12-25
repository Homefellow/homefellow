import json
from pathlib import Path
import subprocess
import tempfile
import unittest

here = Path(__file__).resolve().parent


class Links(unittest.TestCase):
    def build(self, root, profile, good):
        src = root / "profile.json"
        src.write_text(profile)
        output = root / "site"
        p = subprocess.run(["python3", "-IB", here / "build.py", src, output],
                           stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        if good:
            self.assertEqual(p.returncode, 0, p.stderr)
        else:
            self.assertNotEqual(p.returncode, 0)
        return output

    def test_exact_domains_and_identity(self):
        src = (here / "example.json").read_text()
        cfg = json.loads(src)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out = self.build(root, src, True)
            well = out / ".well-known"
            apple, = json.loads((well / "apple-app-site-association").read_text())["applinks"]["details"]
            android, = json.loads((well / "assetlinks.json").read_text())
            self.assertEqual(apple["appIDs"], cfg["appleAppIds"])
            self.assertEqual(apple["components"], [{"/": "/join"}, {"/": "/join/"}])
            self.assertEqual(android["target"]["package_name"], cfg["androidPackage"])
            self.assertEqual(android["target"]["sha256_cert_fingerprints"], cfg["androidFingerprints"])
            self.assertTrue((out / "join/index.html").is_file())
            subprocess.run(["node", here / "test-invite.mjs", out / "join/invite.mjs"], check=True)
            self.build(root, src, False)  # An existing directory is never overwritten.

    def test_bad_configuration(self):
        base = json.loads((here / "example.json").read_text())
        cases = [{"host": "https://example.org"}, {"host": "example.org/path"},
                 {"scheme": "https"}, {"scheme": "two words"}, {"scheme": "data"},
                 {"appleAppIds": ["team"]}, {"androidPackage": ".bad."},
                 {"androidFingerprints": []}, {"androidFingerprints": ["cert"]},
                 {"extra": "typo"}]
        sources = [json.dumps({**base, **c}) for c in cases]
        sources.append('{"host":"ignored.example",' + json.dumps(base)[1:])
        with tempfile.TemporaryDirectory() as tmp:
            for src in sources:
                self.assertFalse(self.build(Path(tmp), src, False).exists())


if __name__ == "__main__":
    unittest.main()
