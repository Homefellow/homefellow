import unittest

from dependencies import PATHS, ROOT, RUNTIME, TESTS, check, edges, standard_library


def graph():
    return {
        name: {("runtime", key) for key in RUNTIME[name].split()}
        | {("dev", key) for key in TESTS.get(name, "").split()}
        for name in PATHS
    }


def command_with(dep):
    return {
        "name": "homefellow-commands",
        "manifest_path": str(ROOT / PATHS["commands"] / "Cargo.toml"),
        "dependencies": [dep],
    }


class DependenciesTest(unittest.TestCase):
    def test_test_dependency_cannot_leak_or_form_a_cycle(self):
        for edge in ("runtime", "build"):
            actual = graph()
            actual["ffi"].add((edge, "mailbox"))
            with self.assertRaisesRegex(ValueError, "ffi changed"):
                check(actual)
        actual = graph()
        actual["core"].add(("dev", "mailbox"))
        with self.assertRaisesRegex(ValueError, "cycle"):
            check(actual)

    def test_alias_optional_and_target_specific_dependencies_are_checked(self):
        dep = {"rename": "util", "name": "homefellow-voice", "optional": True,
               "target": 'cfg(target_os = "ios")', "path": str(ROOT / PATHS["voice"])}
        name, added = edges(command_with(dep))
        actual = graph()
        actual[name].update(added)
        with self.assertRaisesRegex(ValueError, "commands changed"):
            check(actual)

    def test_browser_agent_is_wasm_only_and_cannot_import_providers(self):
        dep = {"name": "oi-kit-agent", "target": 'cfg(target_arch = "wasm32")',
               "uses_default_features": False}
        package = {"name": "homefellow-ask-web",
                   "manifest_path": str(ROOT / PATHS["ask-web"] / "Cargo.toml"),
                   "dependencies": [dep]}
        self.assertEqual(edges(package), ("ask-web", set()))
        for change in ({"target": None}, {"rename": "agent"}, {"uses_default_features": True},
                       {"name": "oi-kit-providers"}):
            with self.assertRaisesRegex(ValueError, "Ask adapter"):
                edges({**package, "dependencies": [dep | change]})

    def test_wrong_source_and_provider_imports(self):
        for dep in ({"name": "homefellow-extra"}, {"name": "homefellow-core"}, {"name": "homefellow-core", "path": str(ROOT)},
                    {"name": "rmcp"}, {"name": "oi-kit-agent", "rename": "agent"},
                    {"name": "training", "path": str(ROOT / "tools")}):
            with self.subTest(dep=dep), self.assertRaises(ValueError):
                edges(command_with(dep))

    def test_disappearing_workspace_is_an_error(self):
        actual = graph()
        del actual["browser"]
        with self.assertRaisesRegex(ValueError, "workspace membership"):
            check(actual)

    def test_plaintext_test_keys_do_not_enter_a_normal_build(self):
        for via in ("agent", "default", "new-feature"):
            pkg = command_with({"name": "homefellow-core", "path": str(ROOT / PATHS["core"]),
                                "features": ["simulator-file-keys"]})
            with self.assertRaisesRegex(ValueError, "test keys"):
                edges(pkg)
            pkg["dependencies"][0]["features"] = []
            pkg["features"] = {via: ["homefellow-core/simulator-file-keys"]}
            with self.assertRaisesRegex(ValueError, "test keys"):
                edges(pkg)

    def test_training_benchmark_and_operational_imports_are_separate(self):
        standard_library("example", "from pathlib import Path\nimport sys")
        for text in ["import metrics", "import os, requests", "from . import bench",
                     "def load():\n    import finetune.models"]:
            with self.subTest(text=text), self.assertRaisesRegex(ValueError, "example"):
                standard_library("example", text)
