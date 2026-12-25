"""Map local compiler paths in shipped Rust and C/C++ code, then check the output."""
import mmap
import os
from pathlib import Path
import shlex
import subprocess
import sys


def prefixes():
    home = Path.home()
    root = Path(__file__).resolve().parents[1]
    mappings = {home: "/build", root: "/build/source"}
    for key, name in (("CARGO_HOME", "cargo"), ("CARGO_TARGET_DIR", "target")):
        if os.environ.get(key):
            mappings[Path(os.environ[key]).resolve()] = f"/build/{name}"
    return sorted(mappings.items(), key=lambda pair: len(str(pair[0])))


def build_environment(args):
    # rustc uses the last matching map. Keep a checkout nested inside the
    # home directory independent of its location, including detached builds.
    env = os.environ.copy()
    rust = env.get("CARGO_ENCODED_RUSTFLAGS")
    flags = rust.split("\x1f") if rust else env.get("RUSTFLAGS", "").split()
    maps = [f"{path}={alias}" for path, alias in prefixes()]
    flags.extend("--remap-path-prefix=" + mapping for mapping in maps)
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    # Stripping debug information still leaves __FILE__ in diagnostics.
    env["CC_SHELL_ESCAPED_FLAGS"] = "1"
    extra = " ".join(shlex.quote("-ffile-prefix-map=" + m) for m in maps)
    # cargo-ndk prepends an Android target to global CFLAGS, which breaks
    # Cargo's host builds of native dependencies.
    prefix = "TARGET_" if args[0] == "ndk" else ""
    for key in (prefix + "CFLAGS", prefix + "CXXFLAGS"):
        env[key] = (env.get(key, "") + " " + extra).strip()
    return env


def worker():
    """Keep the checked output in sync with Wrangler's build command."""
    command = ["worker-build", "--release", "-d", "build", "."]
    subprocess.run(command, check=True, env=build_environment(command))
    for path in ("build/index_bg.wasm", "build/index.js"):
        check(path)


def check(filename):
    maps = prefixes()
    forbidden = {str(path) + "/" for path, _ in maps}
    home = str(Path.home())
    # Also catch a path that only had its home prefix mapped.
    forbidden.update("/build" + p[len(home):] for p in list(forbidden)
                     if p.startswith(home + "/") and p != home + "/")
    forbidden.difference_update(alias + "/" for _, alias in maps)
    with open(filename, "rb") as src, mmap.mmap(src.fileno(), 0, access=mmap.ACCESS_READ) as binary:
        if any(binary.find(os.fsencode(p)) >= 0 for p in forbidden):
            raise SystemExit(
                f"{Path(filename).name} contains a local build path. "
                "Retry with a fresh CARGO_TARGET_DIR to exclude cached CMake objects."
            )


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "cargo":
        os.execvpe("cargo", sys.argv[1:], build_environment(sys.argv[2:]))
    elif sys.argv[1:] == ["worker"]:
        worker()
    elif len(sys.argv) == 3 and sys.argv[1] == "check":
        check(sys.argv[2])
    else:
        sys.exit("usage: build_paths.py cargo ARGS... | worker | check BINARY")
