"""Exact PR reuse of native build outputs on disposable CI runners."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

ANDROID = {
    "android": {"arm64-v8a": "aarch64-linux-android"},
    "android-arm32": {"armeabi-v7a": "armv7-linux-androideabi"},
    "android-test-apks": {"x86_64": "x86_64-linux-android"},
}
IOS = "ios-build"
MAC = "macos"
APPLE = {IOS: "aarch64-apple-ios-sim", MAC: "aarch64-apple-darwin"}

# Keep unknown files, including Rust documentation and embedded data. These
# reviewed guides and test consumers are independent of the native products.
NON_BUILD = (
    "docs/clients.md", "docs/environments.md", "docs/releases.md", "docs/qualification.md",
    "scripts/contracts/test_*.py", "tools/harness/receipts.py", "apps/android/scripts/test-installed.sh",
    "crates/*/tests/*.rs",
    "apps/ios/*.swift", "apps/apple/*.swift", "apps/macos/*.swift",
    "apps/android/app/src/*.kt", "apps/android/app/src/main/res/*.xml", "assets/brand/rendered/*.png",
)
BUILD_SCRIPTS = {
    "apps/ios/scripts/build-ffi.sh": {IOS},
    "apps/macos/scripts/build-ffi.sh": {MAC},
    "apps/android/scripts/build-core.sh": set(ANDROID),
    # This runner builds the cached mailbox on Mac. The iOS build job
    # produces its mailbox directly, before the simulator tests start.
    "tools/harness/apple_tests.py": {MAC},
}
WORKFLOW = ".github/workflows/ci.yml"
HOST = "scripts/ci-host.sh"
INDEPENDENT_JOBS = {
    "android-installed", "android-gradle", "android-test-apks", "android-arm32",
    "ios", IOS, MAC, "browser", "ci-status",
}


def recipe(job, path, data):
    # Remove only known, independent job bodies in our block layout. Retain
    # globals, the active job, unknown syntax and shared YAML anchor definitions.
    if path == WORKFLOW:
        prefix, jobs, body = data.partition(b"\njobs:\n")
        if not jobs or re.search(rb"(?m)^[^\s#]", body):
            return data

        def retain(match):
            name = match[1].decode()
            if name == job or name not in INDEPENDENT_JOBS or re.search(rb"&[^\s&]", match[0]):
                return match[0]
            return b""

        return prefix + jobs + re.sub(rb"(?m)^  ([a-z0-9-]+):\n(?:(?:    [^\n]*)?\n)+", retain, body)
    # The last case installs the emulator image only on the installed-test
    # worker. If its label, terminator or surrounding structure changes, keep it.
    if path == HOST and job != "android-installed":
        prefix, switch, cases = data.rpartition(b'\ncase "$GITHUB_JOB" in\n')
        previous, branch, commands = cases.rpartition(b"\n    android-installed)\n")
        if (switch and branch and previous.endswith(b"\n        ;;")
                and commands.count(b";;") == 1 and b";&" not in commands
                and re.fullmatch(rb"(?:        [^\n]*\n)+        ;;\nesac\n", commands)):
            return prefix + switch + previous + b"\nesac\n"
    return data


def tracked(job, *, native):
    paths = ["."] if native else [
        "Cargo.lock", "rust-toolchain.toml", "*/Cargo.lock", "Cargo.toml", "*/Cargo.toml",
        ".cargo", "vendor", HOST, WORKFLOW, "scripts/ci-cargo-cache.sh", "scripts/build_paths.py",
        "scripts/contracts/native_cache.py", "crates/ffi/generate-bindings.sh",
        "crates/ffi/src/bin/uniffi-bindgen.rs", "apps/*/scripts/build-*.sh",
    ]
    excluded = [name for name, jobs in BUILD_SCRIPTS.items() if job not in jobs]
    if native:
        excluded.extend(NON_BUILD)
    entries = subprocess.check_output([
        "git", "ls-files", "--stage", "-z", "--", *paths, *(":(exclude)" + name for name in excluded),
    ])
    digest = hashlib.sha256()
    for entry in entries.split(b"\0"):
        if not entry:
            continue
        metadata, path = entry.split(b"\t", 1)
        if native and not metadata.startswith((b"100644 ", b"100755 ")):
            return None
        if path in (WORKFLOW.encode(), HOST.encode()):
            name = path.decode()
            contents = subprocess.check_output(["git", "show", ":" + name])
            blob = hashlib.sha256(recipe(job, name, contents)).hexdigest().encode()
            metadata = metadata.split(b" ", 1)[0] + b" " + blob
        digest.update(metadata + b"\t" + path + b"\0")
    return digest.hexdigest() if entries else None


def inputs(job, cargo_digest):
    # Start with the existing rustc, Xcode, image, lockfile, tool and workflow
    # pins. Include *all* tracked inputs by default, including non-Rust sources
    # embedded by include_str!/include_bytes!, new build scripts and configs.
    env = os.environ
    if not env.get("ImageVersion") or env.get("HOMEFELLOW_VOICE_LOCAL", "0") != "0":
        return None
    if subprocess.check_output(["git", "status", "--porcelain", "-z"]):
        return None
    tree = tracked(job, native=True)
    if not tree:
        return None
    flags = {k: v for k, v in env.items() if k.startswith((
        "CARGO_BUILD_", "CARGO_PROFILE_", "CARGO_TARGET_", "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_INCREMENTAL", "RUSTFLAGS", "RUSTC", "CC", "CXX", "CFLAGS", "CPPFLAGS",
        "TARGET_", "HOST_", "AR_", "RANLIB", "LDFLAGS", "CMAKE_", "SDKROOT", "DEVELOPER_DIR",
        "BINDGEN_", "LIBCLANG_PATH", "PKG_CONFIG", "CPATH", "C_INCLUDE_PATH", "CPLUS_INCLUDE_PATH",
        "IPHONEOS_DEPLOYMENT_TARGET", "MACOSX_DEPLOYMENT_TARGET", "HOMEFELLOW_ANDROID_ABIS",
    )) or k in ("AR", "LD", "CARGO_HOME")}
    commands = [["cargo", "-Vv"]]
    if job in APPLE:
        if (env["RUNNER_OS"], env["RUNNER_ARCH"]) != ("macOS", "ARM64"):
            return None
        sdk = "iphonesimulator" if job == IOS else "macosx"
        commands += [["xcrun", "--sdk", sdk, "--show-sdk-build-version"],
                     ["xcrun", "clang", "--version"]]
        if job == MAC:
            if not env.get("OPENSSL_ROOT_DIR"):
                return None
            flags["openssl"] = str(Path(env["OPENSSL_ROOT_DIR"]).resolve())
            commands.append([Path(env["OPENSSL_ROOT_DIR"]) / "bin/openssl", "version", "-a"])
    else:
        if ((env["RUNNER_OS"], env["RUNNER_ARCH"]) != ("Linux", "X64")
                or env.get("HOMEFELLOW_ANDROID_ABIS") != " ".join(ANDROID[job])):
            return None
        ndk = Path(env["ANDROID_NDK_HOME"])
        properties = (ndk / "source.properties").read_text()
        if f"Pkg.Revision = {env['ANDROID_NDK_VERSION']}" not in properties.splitlines():
            return None
        flags["ndk"] = properties
        commands.append([ndk / "toolchains/llvm/prebuilt/linux-x86_64/bin/clang", "--version"])
    versions = [subprocess.check_output(cmd, text=True).strip() for cmd in commands]
    if not all(versions):
        return None
    digest = hashlib.sha256(tree.encode())
    digest.update(json.dumps([cargo_digest, flags, versions], sort_keys=True).encode())
    return f"native-{job}-{digest.hexdigest()}"


def outputs(job):
    if job in APPLE:
        app = Path("apps/ios" if job == IOS else "apps/macos")
        generated = app / "Generated"
        framework = generated / "HomefellowFFI.xcframework"
        library = framework / ("ios-arm64-simulator" if job == IOS else "macos-arm64")
        return [generated / "homefellow_ffi.swift",
                framework / "Info.plist", library / "libhomefellow_ffi.a",
                library / "Headers/homefellow_ffiFFI.h", library / "Headers/module.modulemap",
                app / "build/homefellow-mailbox"] + ([generated / "voice.yml"] if job == IOS else [])
    app = Path("apps/android/app")
    files = [] if job == "android-arm32" else [app / "build/generated/uniffi/uniffi/homefellow_ffi/homefellow_ffi.kt"]
    for abi in ANDROID[job]:
        folder = app / "src/main/jniLibs" / abi
        files.append(folder / "libhomefellow_ffi.so")
        if abi != "armeabi-v7a":
            files.append(folder / "libc++_shared.so")
    return files


def verified_dependencies(job, target):
    # Never publish when a Rust include crosses into any excluded area.
    # Cargo's dep-info includes transitive inputs of each binary.
    targets = [APPLE[job]] if job in APPLE else ANDROID[job].values()
    deps = [target / triple / "release/libhomefellow_ffi.d" for triple in targets]
    if job in APPLE:
        deps.append(target / "debug/homefellow-mailbox.d")
    for path in deps:
        data = path.read_bytes() if path.is_file() else b""
        if (b": " not in data or b"/crates/" not in data
                or re.search(rb"[/ ](?:apps|assets/brand|tests|docs|scripts|tools/harness|\.github/workflows)/", data)):
            return False
    return True


def manifest(folder, key, files):
    hashes = {}
    for name in files:
        path = folder / name
        if (path.resolve() != path or not path.is_file() or not path.stat().st_size
                or (name.name == "homefellow-mailbox" and not os.access(path, os.X_OK))):
            raise ValueError(f"Missing or invalid native output: {name}")
        with path.open("rb") as stream:
            hashes[str(name)] = hashlib.file_digest(stream, "sha256").hexdigest()
    return json.dumps(dict(key=key, files=hashes), sort_keys=True)


def copy_outputs(source, destination, files):
    # Never take paths from the cache or copy entire build directories.
    for name in files:
        path = destination / name
        path.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source / name, path)


def restore(cache, key, files):
    try:
        if (cache / "manifest.json").read_text() != manifest(cache, key, files):
            return False
    except (OSError, ValueError):
        return False
    copy_outputs(cache, Path.cwd(), files)
    return True


def stage(cache, key, files):
    record = manifest(Path.cwd(), key, files)
    if cache.exists():
        shutil.rmtree(cache)
    copy_outputs(Path.cwd(), cache, files)
    (cache / "manifest.json").write_text(record)


def main(action, value):
    job = os.environ["GITHUB_JOB"]
    temp = Path(os.environ["RUNNER_TEMP"]).resolve()
    event = os.environ["GITHUB_EVENT_NAME"]
    seed = event == "push" and os.environ.get("GITHUB_REF") == "refs/heads/main"
    if ((event != "pull_request" and not (seed and action in ("key", "stage")))
            or Path(os.environ["CARGO_TARGET_DIR"]).resolve() != temp / "target"):
        sys.exit("Expected a disposable PR build or main cache producer")
    cache = temp / "native"
    files = outputs(job)
    if action == "key":
        app = "apps/ios" if job == IOS else "apps/macos"
        folders = ((app + "/Generated", app + "/build") if job in APPLE else
                   ("apps/android/app/src/main/jniLibs", "apps/android/app/build/generated/uniffi"))
        if any(os.path.lexists(path) for path in folders):
            sys.exit("Expected a clean checkout before the native build")
        key = inputs(job, value)
        if key:
            # Main builds the standard optimized simulator library. On a
            # cold PR we use opt-level 1, so keep the two identities distinct.
            if job == IOS and not seed:
                print("optimized=" + key)
                key = "opt1-" + key
            print("native=" + key)
        else:
            print("Unknown native inputs. Building without native reuse.", file=sys.stderr)
    elif action == "restore":
        if restore(cache, value, files):
            with open(os.environ["GITHUB_ENV"], "a") as out:
                print("HF_NATIVE_HIT=true", file=out)
        else:
            print("Invalid native cache. Rebuilding from the checkout.")
    elif action == "stage":
        if verified_dependencies(job, temp / "target"):
            stage(cache, value, files)
            with open(os.environ["GITHUB_OUTPUT"], "a") as out:
                print("ready=true", file=out)
        else:
            print("Cannot confirm native inputs from Cargo dep-info. Skipping cache save.")
    else:
        sys.exit("Expected key, restore or stage")


if __name__ == "__main__":
    if sys.argv[1:] == ["cargo"]:
        key = tracked(os.environ["GITHUB_JOB"], native=False)
        if not key:
            sys.exit("Expected tracked Cargo inputs")
        print(key)
    else:
        main(*sys.argv[1:])
