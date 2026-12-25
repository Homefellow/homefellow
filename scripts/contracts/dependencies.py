"""Keep the five workspace roots and their local package dependencies explicit."""
import ast
import graphlib
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
# Each row lists direct dependencies. A test edge can never become a runtime
# edge just because another platform, optional feature or alias enables it.
LIBRARIES = {
    "protocol": "",
    "wake-client": "",
    "voice": "",
    "near": "",
    "core": "protocol",
    "commands": "core protocol",
    "mailbox": "protocol wake-client",
    "mailbox-client": "protocol",
    "ffi": "commands core mailbox-client near protocol voice",
    "node": "core mailbox mailbox-client near protocol",
    "cli": "ffi",
    "sim": "core mailbox protocol",
}
OTHER = {
    "browser": ("apps/web", "commands core mailbox protocol"),
    "cloudflare": ("services/mailbox", "mailbox protocol wake-client"),
    "wake": ("services/wake", "wake-client"),
    "relay-check": ("services/relay/check", ""),
}
TESTS = {
    "cli": "mailbox protocol",
    "ffi": "mailbox",
    "mailbox": "core mailbox-client",
    "mailbox-client": "core",
    "node": "mailbox mailbox-client",
    "sim": "core mailbox-client",
}
PATHS = {name: f"crates/{name}" for name in LIBRARIES} | {
    name: path for name, (path, _) in OTHER.items()
}
# A second target in the browser workspace, isolated from the household files.
RUNTIME = LIBRARIES | {name: deps for name, (_, deps) in OTHER.items()}
PATHS["ask-web"] = "apps/web/agent"
RUNTIME["ask-web"] = ""


def packages():
    for root in [".", *(path for path, _ in OTHER.values())]:
        data = subprocess.check_output([
            "cargo", "metadata", "--locked", "--offline", "--no-deps",
            "--format-version", "1", "--manifest-path", f"{root}/Cargo.toml",
        ], cwd=ROOT)
        yield from json.loads(data)["packages"]


def standard_library(path, source):
    """Keep standalone tools usable without the training or site environments."""
    for node in ast.walk(ast.parse(source, filename=str(path))):
        if isinstance(node, ast.ImportFrom):
            names = ["." * node.level + (node.module or "")]
        elif isinstance(node, ast.Import):
            names = [alias.name for alias in node.names]
        else:
            continue
        for name in names:
            if name.partition(".")[0] not in sys.stdlib_module_names:
                raise ValueError(f"{path}:{node.lineno} imports {name} outside the standard library")


def edges(package):
    name = package["name"].removeprefix("homefellow-")
    path = Path(package["manifest_path"]).parent
    if name not in PATHS or path != ROOT / PATHS[name]:
        raise ValueError(f"unclassified package {name} in {path}")
    for feature, values in package.get("features", {}).items():
        for target in values:
            if target.rsplit("/", 1)[-1] not in {"file-keys", "simulator-file-keys"}:
                continue
            if (name, feature, target) not in {
                ("ffi", "file-keys", "homefellow-core/simulator-file-keys"),
                ("ffi", "default", "file-keys"),
            }:
                raise ValueError(f"{name}/{feature} enables test keys")
    actual = set()
    for dep in package["dependencies"]:
        key = dep["name"].removeprefix("homefellow-")
        if dep["name"].startswith("oi-kit-") or key == "rmcp":
            browser_agent = (
                name == "ask-web" and key in {"oi-kit-agent", "oi-kit-provider-types", "rmcp"}
                and dep.get("target") == 'cfg(target_arch = "wasm32")'
                and dep.get("uses_default_features") is False
            )
            if (name != "core" and not browser_agent) or dep.get("rename"):
                raise ValueError(f"{name} must use the Ask adapter for {key}")
        if not dep.get("path") and not dep["name"].startswith("homefellow-") and key not in PATHS:
            continue
        if key not in PATHS or Path(dep.get("path") or ".") != ROOT / PATHS[key]:
            raise ValueError(f"{name} depends on an unclassified path or external copy of {key}")
        if name != "sim" and {"file-keys", "simulator-file-keys"}.intersection(dep.get("features", [])):
            raise ValueError(f"{name} enables test keys in {key}")
        actual.add((dep.get("kind") or "runtime", key))
    return name, actual


def check(graph):
    if set(graph) != set(PATHS):
        raise ValueError(f"workspace membership changed: {sorted(set(graph) ^ set(PATHS))}")
    try:
        graphlib.TopologicalSorter({
            name: {key for _, key in deps} for name, deps in graph.items()
        }).prepare()
    except graphlib.CycleError as error:
        raise ValueError("dependency cycle including tests: " + " -> ".join(error.args[1])) from error
    for name, actual in sorted(graph.items()):
        expected = {("runtime", key) for key in RUNTIME[name].split()}
        expected.update(("dev", key) for key in TESTS.get(name, "").split())
        if actual != expected:
            raise ValueError(f"{name} changed local dependencies: {sorted(actual ^ expected)}")


def main():
    manifests = {"Cargo.toml", "vendor/oi-kit-local-inference/Cargo.toml"}
    manifests.update(f"{path}/Cargo.toml" for path in PATHS.values())
    tracked = set(subprocess.check_output(
        ["git", "ls-files", "*Cargo.toml"], cwd=ROOT, text=True,
    ).splitlines())
    if manifests != tracked:
        raise ValueError(f"classify Cargo workspaces: {sorted(tracked ^ manifests)}")
    tool = "tools/bench.py"
    standard_library(tool, (ROOT / tool).read_text(encoding="utf-8"))
    graph = dict(map(edges, packages()))
    check(graph)
    print(f"Rust dependencies checked across {len(graph)} packages, including tests and optional targets")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, subprocess.CalledProcessError, OSError) as error:
        sys.exit(str(error))
