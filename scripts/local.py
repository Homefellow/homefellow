#!/usr/bin/env python3
"""Run one foreground Homefellow preview per checkout. Use fictional data only."""
import argparse
import fcntl
import json
import os
from pathlib import Path
import re
import shutil
import signal
import socket
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
WEB = ROOT / "apps/web"
STATE = ROOT / ".homefellow"
DEBUG = ROOT / "target/debug"
MAILBOX = DEBUG / "homefellow-mailbox"
NATIVE = ("android", "ios", "macos")
PROFILES = ("browser", "household", "mailbox", *NATIVE)
BUILD_PEERS = "cargo build --locked --target-dir target -p homefellow-cli -p homefellow-mailbox"
BUILD_WEB = "npm --prefix apps/web run build"

if sys.version_info < (3, 11):
    sys.exit("Homefellow requires Python 3.11 or newer.")

sys.path.insert(0, str(ROOT / "scripts"))
from channel import offline_gradle


def environment():
    # A developer's live model, gallery, service and channel settings don't apply here.
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(("HF_", "HOMEFELLOW_", "ORG_GRADLE_PROJECT_HF_", "NODE_"))}
    return dict(env, RUSTUP_AUTO_INSTALL="0", CARGO_NET_OFFLINE="true",
                CARGO_TARGET_DIR=str(ROOT / "target"), BUILD_DIR=str(WEB / "dist"),
                GALLERY_DIR=str(STATE / "no-gallery"))


def probe(*cmd):
    try:
        return subprocess.check_output(cmd, cwd=ROOT, env=environment(), text=True,
                                       stderr=subprocess.DEVNULL, timeout=8).strip()
    except (OSError, subprocess.SubprocessError):
        return ""


def doctor(profile):
    browser = profile == "browser"
    native = profile in NATIVE
    tools = ["Python 3.11+"]
    missing = []
    build = None

    def need(name, ok):
        tools.append(name)
        if not ok:
            missing.append(name)

    def commands(*names):
        for name in names:
            need(name, shutil.which(name))

    if browser:
        need("Node 24", probe("node", "--version").startswith("v24."))
        files = ("index.html", "main.js", "prepare.js", "core.wasm", "agent/oi-kit_bg.wasm")
        if not all((WEB / "dist" / name).is_file() for name in files):
            commands("git", "bash", "npm", "cargo", "rustup")
            targets = probe("rustup", "target", "list", "--installed").splitlines()
            for target in ("wasm32-wasip1", "wasm32-unknown-unknown"):
                need("rustup target add " + target, target in targets)
            need("wasm-bindgen 0.2.130", probe(os.getenv("WASM_BINDGEN", "wasm-bindgen"),
                                              "--version") == "wasm-bindgen 0.2.130")
            if sdk := os.getenv("WASI_SDK_PATH"):
                for tool in ("bin/clang", "bin/llvm-ar"):
                    need("WASI SDK: " + tool, shutil.which(str(Path(sdk) / tool)))
                need("WASI SDK: share/wasi-sysroot", (Path(sdk) / "share/wasi-sysroot").is_dir())
            else:
                commands(os.getenv("CC_wasm32_wasip1", "clang"), os.getenv("AR_wasm32_wasip1", "llvm-ar-18"))
                need("WASI_SYSROOT with wasi-libc",
                     Path(os.getenv("WASI_SYSROOT") or WEB / ".build/wasi/usr").is_dir())
            need("npm --prefix apps/web ci", (WEB / "node_modules/esbuild").is_dir())
            build = "First up compiles offline. Prepare with cargo fetch --locked --manifest-path apps/web/Cargo.toml"
        setup = "See apps/web/README.md#run-it. Rebuild changes with " + BUILD_WEB
        check = "npm --prefix apps/web run test:requests"
        services = "Loopback static files only. Rivera devices and mailbox in browser IndexedDB"
    else:
        if not MAILBOX.exists() or native:
            commands("git", "bash", "cargo", "rustup", "cmake")
            need("Rust from rust-toolchain.toml", probe("rustc", "--version"))
        need(BUILD_PEERS, os.access(MAILBOX, os.X_OK) and
             (profile != "household" or os.access(DEBUG / "homefellow-cli", os.X_OK)))
        setup = "Follow CONTRIBUTING.md for Rust and build in this checkout's target directory"
        check = "scripts/test-household.sh quick"
        services = "Loopback Rust mailbox, no wake relay"
    if native:
        targets = probe("rustup", "target", "list", "--installed").splitlines()
        if profile == "android":
            commands("java", "javac", "cargo-ndk")
            try:
                offline_gradle()
            except ValueError as error:
                need(str(error), False)
            sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Android/Sdk"))
            need("Android SDK Platform 37.2 (ANDROID_HOME)", (sdk / "platforms/android-37.2").is_dir())
            # verify-apk.sh inspects, checks alignment and verifies the signed Dev package.
            for tool in ("aapt2", "zipalign", "apksigner"):
                candidates = (sdk / "build-tools").glob("*/" + tool)
                need("Android SDK Build-Tools: " + tool,
                     any(path.is_file() and os.access(path, os.X_OK) for path in candidates))
            need("Android NDK 29.0.14206865", (sdk / "ndk/29.0.14206865").is_dir())
            for arch in ("aarch64-linux-android", "armv7-linux-androideabi", "x86_64-linux-android"):
                need("rustup target add " + arch, arch in targets)
            setup = "See apps/android/README.md for JDK 17, SDK, NDK and Gradle setup"
        else:
            need("macOS with Xcode", sys.platform == "darwin")
            commands("xcodebuild", "xcodegen", "swift")
            if profile == "ios":
                need("rustup target add aarch64-apple-ios-sim", "aarch64-apple-ios-sim" in targets)
            setup = "See apps/apple/README.md for Xcode and Rust setup"
        services += ". Homefellow Dev only. No model base URL. Use a fresh disposable device"
        check = "python3 -IB -m unittest discover -s scripts/contracts -p test_channels.py"
    return dict(profile=profile, tools=tools, missing=missing, setup=setup, build=build, services=services,
                state=str(STATE), check=check)


def output(data, machine):
    if machine:
        print(json.dumps(data), flush=True)
    else:
        for key, value in data.items():
            if value:
                print(key.capitalize(), ", ".join(value) if isinstance(value, list) else value, flush=True)


def stop():
    # Only the owner can reap its child. Never signal a PID from disk.
    with socket.socket(socket.AF_UNIX) as client:
        client.settimeout(10)
        try:
            client.connect("control")
        except (FileNotFoundError, ConnectionRefusedError):
            raise RuntimeError("Checkout is busy with a foreground task. Use Ctrl+C there.") from None
        if client.recv(7, socket.MSG_WAITALL) != b"stopped":
            raise RuntimeError("Launcher did not confirm shutdown")
        return "Stopped"


def task(cmd, env, log_name, cwd=ROOT):
    log = STATE / log_name
    print(f"Running {' '.join(cmd)}. Follow {log}", file=sys.stderr, flush=True)
    with log.open("w") as output:
        # Own the whole foreground task, including any compiler or harness children.
        process = subprocess.Popen(cmd, cwd=cwd, env=env, stdout=output,
                                   stderr=subprocess.STDOUT, start_new_session=True)
        try:
            return process.wait()
        except KeyboardInterrupt:
            if process.poll() is None:
                os.killpg(process.pid, signal.SIGTERM)
                try:
                    process.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    os.killpg(process.pid, signal.SIGKILL)
                    process.wait()
            raise


def build_native(profile, env, url, report):
    cmd = [sys.executable, "-IB", "scripts/channel.py", "build", "development", profile, "--local"]
    env.update(HF_MAILBOX_ADDRESS=url, HF_CHANNEL="development", HF_MODEL_BASE_URL="", HF_WAKE_RELAY="")
    if task(cmd, env, "build.log"):
        raise RuntimeError(f"Dev build failed. Check {STATE / 'build.log'} and prepare dependencies offline")
    report["build"] = f"org.homefellow.app.dev built only. See {STATE / 'build.log'}"
    if profile == "android":
        port = url.rsplit(":", 1)[1]
        report["forward"] = f"adb -s SERIAL reverse tcp:{port} tcp:{port}"
        report["remove"] = f"adb -s SERIAL reverse --remove tcp:{port}"


def launch(profile, env, report, machine):
    browser = profile == "browser"
    name = "browser" if browser else "mailbox"
    saved = Path(name + ".port")
    port = int(saved.read_text()) if saved.exists() else 0
    if saved.exists() and not 1 <= port <= 65535:
        raise ValueError("Invalid saved port")
    if browser:
        cmd = ["node", "scripts/serve.mjs"]
        env["PORT"] = str(port)
        pattern = r"Local preview on port (\d+)"
    else:
        cmd = [MAILBOX, f"127.0.0.1:{port}", STATE / "mail.sqlite"]
        pattern = r"mailbox listening on 127\.0\.0\.1:(\d+)"
    log = Path(name + ".log")
    with log.open("w") as out, log.open() as lines, socket.socket(socket.AF_UNIX) as control:
        Path("control").unlink(missing_ok=True)
        control.bind("control")
        control.settimeout(0.25)
        child = subprocess.Popen(cmd, env=env, cwd=WEB if browser else ROOT,
                                 stdout=out, stderr=subprocess.STDOUT)
        peer = None
        try:
            deadline = time.monotonic() + 15
            while child.poll() is None and time.monotonic() < deadline:
                line = lines.readline()
                if line:
                    break
                time.sleep(0.05)
            else:
                line = ""
            match = re.fullmatch(pattern, line.strip())
            if not match or not 1 <= int(match[1]) <= 65535 or (port and int(match[1]) != port):
                raise RuntimeError(f"Cannot start {name}. Check the saved port and {STATE / log}")
            port = int(match[1])
            with socket.create_connection(("127.0.0.1", port), timeout=3):
                pass
            saved.write_text(str(port))
            url = f"http://127.0.0.1:{port}"
            if profile in NATIVE:
                build_native(profile, env, url, report)
            if child.poll() is not None:
                raise RuntimeError(f"{name} exited. Check {STATE / log}")
            report.update(url=url + ("/?scene=today" if browser else ""), port=port,
                          stop="Ctrl+C or python3 scripts/local.py down")
            control.listen()
            output(dict(status="Ready", **report), machine)
            while child.poll() is None:
                try:
                    peer, _ = control.accept()
                    break
                except TimeoutError:
                    pass
            else:
                raise RuntimeError(f"{name} exited. Check {STATE / log}")
        finally:
            Path("control").unlink(missing_ok=True)
            child.terminate()
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()
            if peer:
                with peer:
                    peer.sendall(b"stopped")


def run(args):
    profile = args.profile
    if args.action != "down":
        report = doctor(profile)
        if args.action == "doctor" or report["missing"]:
            output(dict(status="Missing prerequisites" if report["missing"] else "Ready", **report), args.json)
            return int(bool(report["missing"]))
    os.umask(0o077)
    STATE.mkdir(exist_ok=True)
    if STATE.is_symlink() or STATE.stat().st_uid != os.getuid() or STATE.stat().st_mode & 0o077:
        raise RuntimeError("Expected a private .homefellow directory owned by you")
    os.chdir(STATE)  # Relative Unix socket paths work even in deeply nested clones.
    if any(path.is_symlink() for path in STATE.iterdir()):
        raise RuntimeError("Unexpected link in checkout state")
    with Path("lock").open("a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            if args.action != "down":
                raise RuntimeError("This checkout is busy. Stop its preview first.")
            output(dict(status=stop()), args.json)
            return 0
        if args.action == "down":
            output(dict(status="Already stopped"), args.json)
            return 0
        env = environment()
        if report["build"]:
            # Pin an existing sysroot so core.sh cannot enter its Ubuntu download path.
            env["WASI_SYSROOT"] = env.get("WASI_SYSROOT") or str(WEB / ".build/wasi/usr")
            if task(["node", "scripts/compile.mjs"], env, "build.log", WEB):
                raise RuntimeError(f"Offline build failed. Check {STATE / 'build.log'} and run {BUILD_WEB}")
            report["build"] = "Built offline"
        if profile == "household":
            cmd = [sys.executable, "-IB", "tools/harness/mixed.py"]
            if task(cmd, dict(env, TMPDIR=str(STATE)), "household.log"):
                raise RuntimeError(f"Household exercise failed. Check {STATE / 'household.log'}")
            output(dict(status="Passed", **report), args.json)
        else:
            launch(profile, env, report, args.json)
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("doctor", "up", "down"))
    parser.add_argument("profile", nargs="?", choices=PROFILES, default="browser")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    try:
        return run(args)
    except KeyboardInterrupt:
        return 130
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        output(dict(status="Failed", error=str(error), state=str(STATE)), args.json)
        return 1


if __name__ == "__main__":
    for sig in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, signal.default_int_handler)
    sys.exit(main())
