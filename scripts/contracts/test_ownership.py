"""Cross-check the declared update roots and review scopes without network access."""
import json
import re
import subprocess
import unittest
from pathlib import Path


def roots(name):
    paths = subprocess.check_output(["git", "ls-files", "-z", name, "*/" + name])
    return {str(Path("/") / Path(file.decode()).parent) for file in paths.split(b"\0") if file}


class Ownership(unittest.TestCase):
    def test_contributor_tree(self):
        tracked = set(subprocess.check_output(["git", "ls-files", "-z"]).decode().split("\0"))
        for name in ("apps/web/ui/riveras/breakfast.webp", "apps/web/licenses/english-package.txt",
                     "apps/web/tests/client-smoke.txt", "bench/submissions/example.json"):
            self.assertIn(name, tracked)
        private = ("bench/output/", "bench/results/", "services/web/", "store/",
                   "tools/store-art/", "scripts/store/")
        self.assertEqual(sorted(name for name in tracked if name.startswith(private)), [])
        self.assertNotIn("tools/metrics.py", tracked)
        # Local recipes and tests only. Review additions before exposing any new input.
        recipes = {
            "README.md",
            "build_dpo_pairs.py",
            "check_leakage.py",
            "checkpoint.py",
            "filter_sft.py",
            "generate_train.py",
            "prepare_v1_models.py",
            "qat.py",
            "test_finetune_qat.py",
            "test_pipeline.py",
            "test_prepare_v1_models.py",
            "train_dpo.py",
            "train_sft.py",
            "training.py",
        }
        self.assertEqual({name for name in tracked if name.startswith("tools/finetune/")},
                         {"tools/finetune/" + name for name in recipes})

    def test_all_independent_lockfiles_have_update_coverage(self):
        # This repository uses block lists and explicit directories in both groups.
        groups = Path(".github/dependabot.yml").read_text().split("  - package-ecosystem: ")[1:]
        for ecosystem, lock in (("cargo", "Cargo.lock"), ("npm", "package-lock.json")):
            with self.subTest(ecosystem=ecosystem):
                sections = [s for s in groups if s.splitlines()[0].strip() == ecosystem]
                actual = re.findall(r"^      - (/\S*)$", "\n".join(sections), re.M)
                self.assertCountEqual(actual, roots(lock))
                self.assertTrue(all("interval: weekly" in s for s in sections))
        cargo = next(g for g in groups if g.startswith("cargo\n"))
        for dep in ("oi-kit-*", "iroh", "worker"):
            self.assertIn("dependency-name: " + dep + "\n", cargo)
        browser = next((g for g in groups if g.startswith("npm\n") and "/apps/web\n" in g), "")
        self.assertTrue(browser, "Missing browser npm root")
        for dep in ("@wllama/wllama", "@wllama/wllama-compat", "onnxruntime-web"):
            self.assertIn(f'dependency-name: "{dep}"\n', browser)

    def test_browser_engine_pins_match_both_model_manifests(self):
        web = Path("apps/web")
        packages = json.loads((web / "package.json").read_text())["dependencies"]
        for size in ("compact", "release"):
            release = json.loads((web / "ui/ask" / (size + ".json")).read_text())
            for runtime in ("@wllama/wllama", "@wllama/wllama-compat"):
                self.assertEqual("@wllama/wllama@" + packages[runtime], release["runtime"])

    def test_model_and_font_notices_stay_with_the_sources(self):
        for manifest in ("assets/lists/models.json", "assets/lists/voice_models.json",
                         "apps/web/ui/ask/release.json", "apps/web/ui/ask/compact.json"):
            content = json.loads(Path(manifest).read_text())
            items = content.get("models", [content])
            self.assertTrue(items, manifest)
            for item in items:
                self.assertTrue(item.get("notice", "").strip(), manifest)
                self.assertRegex(item["sha256"], r"^[a-f0-9]{64}$", manifest)
        for folder in (Path("assets/fonts"),):
            self.assertTrue(list(folder.glob("*.ttf")))
            for font in folder.glob("*"):
                if font.suffix in (".ttf", ".woff2"):
                    family = font.stem.split("-")[0].lower()
                    notice = folder / f"OFL-{family}.txt"
                    self.assertIn("SIL OPEN FONT LICENSE", notice.read_text().upper(), font)
        for folder in roots("package-lock.json"):
            self.assertIs(json.loads((Path(folder[1:]) / "package.json").read_text())["private"], True)

    def test_paths_have_a_reviewer_and_a_fallback(self):
        owners = {}
        for line in Path(".github/CODEOWNERS").read_text().splitlines():
            if line.strip() and not line.lstrip().startswith("#"):
                path, *reviewers = line.split()
                self.assertTrue(any(r.startswith("@") for r in reviewers), path)
                owners[path] = reviewers
        self.assertIn("*", owners)
        for area in ("apps/apple", "apps/ios", "apps/macos", "apps/android", "apps/web",
                     "crates", "assets", "tools", "bench", "vendor", "services",
                     "scripts", "docs", ".github"):
            self.assertIn("/" + area + "/", owners)
