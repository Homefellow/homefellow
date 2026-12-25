#!/usr/bin/env python3
"""Remote build, test, and screenshot harness for the native macOS app (`apps/macos/`),
running on a build Mac over SSH via `HOMEFELLOW_IOS_HOST` (the same host used by `tools/harness/app.py`).

    python3 tools/harness/mac.py build [--debug-only|--release]
        Sync repository to the build Mac and run `apps/macos/build.sh`.
    python3 tools/harness/mac.py test
        Sync, build Debug-only, and run `HomefellowMacTests` via `xcodebuild test`.
    python3 tools/harness/mac.py preview-shot [light|dark] [all]
        Launch the built Debug macOS app with `-HFPreview 1` on the Mac's active GUI session and copy the
        PNG it writes of each place in the sidebar back to `tools/harness/out/mac-shots/` (or
        `HOMEFELLOW_MAC_SHOTS`). With `all`, also the Settings tabs, the ways in before there's a household,
        and the sheets, each drawn in a window of its own (needs an active logged-in session on the Mac);
        `HOMEFELLOW_MAC_SHOTS_ONLY=sheet-add,settings` keeps only the extras whose names hold one of those words;
        `HOMEFELLOW_MAC_SHOT_ARGS` adds launch arguments (`-HFMacSnapshotClicks "name-900@x,y"`: real clicks on
        Today below Large, each pictured with the popover it opens).
    python3 tools/harness/mac.py stress [runs] [rounds] [-- launch arguments]
        Launch the built Debug app with the preview home `runs` times (default 10), each changing places quickly
        around an event or a to-do in a popover about 900 pt wide for `rounds` rounds (default 40; the app's
        `-HFMacStressLog`), and count the runs that crashed. More launch arguments after `--`
        (`-HFMacStressOpen 0`, `-HFMacStressClick 1`, `-HFMacStressWidth 1280`). Exits 1 if any run crashed.

Environment:
    HOMEFELLOW_IOS_HOST     SSH host alias for the build Mac (required)
    HOMEFELLOW_IOS_DIR      Remote build directory under $HOME (default Development/homefellow-app-build)
"""

import os
import subprocess
import sys
import time
from pathlib import Path

import hf
from apple_sync import mirror
from hf import Failure, mac

APP = f"{hf.DIR}/apps/macos/build/Build/Products/Debug/Homefellow.app"
SHOTS = Path(os.environ.get("HOMEFELLOW_MAC_SHOTS", str(hf.OUT / "mac-shots"))).resolve()


def sync():
    host = hf.require_host()
    mirror(host, hf.DIR)


def build(debug_only=False):
    host = hf.require_host()
    voice = hf.local_voice()
    sync()
    flag = " --debug-only" if debug_only else ""
    p = subprocess.run(["ssh", "-o", "BatchMode=yes", host,
                        f"HOMEFELLOW_VOICE_LOCAL={voice} sh {hf.DIR}/apps/macos/build.sh{flag}"])
    if p.returncode != 0:
        raise Failure("macOS app build failed")


def test():
    host = hf.require_host()
    build(debug_only=True)
    p = subprocess.run(
        [
            "ssh",
            "-o",
            "BatchMode=yes",
            host,
            f"cd {hf.DIR}/apps/macos && xcodebuild test -project Homefellow.xcodeproj "
            f"-scheme Homefellow -destination 'platform=macOS' -derivedDataPath build 2>&1 "
            f"| grep -E \"Test Case .*(passed|failed)|Executed|error:|TEST (SUCCEEDED|FAILED)\" | tail -60",
        ],
        capture_output=True,
        text=True,
    )
    print(p.stdout)
    if "** TEST SUCCEEDED **" not in p.stdout:
        raise Failure("HomefellowMacTests failed")
    print("HomefellowMacTests passed")


def preview_shot(look="light", extras=False):
    host = hf.require_host()
    if subprocess.run(["ssh", "-o", "BatchMode=yes", host, f"test -d {APP}"]).returncode != 0:
        raise Failure(f"no macOS app at {host}:{APP}; run tools/harness/mac.py build --debug-only")
    SHOTS.mkdir(parents=True, exist_ok=True)
    remote_dir = f"/tmp/hf-mac-shots-{os.getpid()}"
    # HOMEFELLOW_MAC_SHOTS_ONLY=sheet-add,settings draws only the extras whose names hold one of those words.
    only_words = os.environ.get("HOMEFELLOW_MAC_SHOTS_ONLY", "").strip()
    only = f' -HFMacSnapshotOnly "{only_words}"' if only_words else ""
    # HOMEFELLOW_MAC_SHOT_ARGS='-HFMacSnapshotClicks "todo-click-900@700,300"' passes more launch arguments.
    more = os.environ.get("HOMEFELLOW_MAC_SHOT_ARGS", "").strip()
    if more:
        only += " " + more
    mac(f"rm -rf '{remote_dir}' && mkdir -p '{remote_dir}'")
    mac(f"""
    osascript -e 'tell application "Homefellow" to quit' 2>/dev/null || true
    sleep 0.5
    open -n "{APP}" --args -HFPreview 1 -HFPreviewAllApps 1 -HFAppearance "{look}" -HFMacSnapshotDir "{remote_dir}" -HFMacSnapshotExtras {1 if extras else 0}{only}
    i=0
    pid=""
    while [ $i -lt {900 if extras else 240} ]; do
        if [ -f "{remote_dir}/done.txt" ]; then exit 0; fi
        # Launched over ssh the app isn't made active, and an inactive app draws every window as one behind (its
        # switches, selection and title greyed): bring this build's own copy (found by its path) to the front.
        # (By its executable's path: a pattern over whole command lines would find this script's own shell.)
        if [ -z "$pid" ]; then
            for p in $(pgrep -x Homefellow); do
                case "$(ps -o comm= -p $p)" in *"{APP}/Contents/MacOS/Homefellow") pid=$p ;; esac
            done
        fi
        if [ -n "$pid" ] && [ $((i % 4)) -eq 0 ]; then
            osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $pid) to true" >/dev/null 2>&1 || true
        fi
        sleep 0.5; i=$((i+1))
    done
    exit 1
    """)
    subprocess.run(["rsync", "-a", "--include=*.png", "--exclude=*", f"{host}:{remote_dir}/", f"{SHOTS}/"], check=True)
    mac(f"rm -rf '{remote_dir}'", check=False)
    pngs = sorted(SHOTS.glob("*.png"))
    if not pngs:
        raise Failure("no macOS screenshots were written")
    for p in pngs:
        print(f"saved {p}")


def stress(runs=10, rounds=40, more=""):
    host = hf.require_host()
    if subprocess.run(["ssh", "-o", "BatchMode=yes", host, f"test -d {APP}"]).returncode != 0:
        raise Failure(f"no macOS app at {host}:{APP}; run tools/harness/mac.py build --debug-only")
    remote_dir = f"/tmp/hf-mac-stress-{os.getpid()}"
    # Each run: launch, keep this build's copy in front, wait for it to finish ("done" in its log) or to exit.
    p = subprocess.run(["ssh", "-o", "BatchMode=yes", host, f"""
    rm -rf '{remote_dir}' && mkdir -p '{remote_dir}'
    crashed=0
    for r in $(seq 1 {runs}); do
        osascript -e 'tell application "Homefellow" to quit' >/dev/null 2>&1 || true
        sleep 0.5
        log="{remote_dir}/run-$r.txt"
        open -n "{APP}" --args -HFPreview 1 -HFPreviewAllApps 1 -HFAppearance light -HFMacStressLog "$log" -HFMacStress {rounds} {more}
        pid=""; i=0
        while [ $i -lt 1200 ]; do
            if [ -z "$pid" ]; then
                for q in $(pgrep -x Homefellow); do
                    case "$(ps -o comm= -p $q)" in *"{APP}/Contents/MacOS/Homefellow") pid=$q ;; esac
                done
            fi
            if [ -n "$pid" ] && [ $((i % 6)) -eq 0 ]; then
                osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $pid) to true" >/dev/null 2>&1 || true
            fi
            if [ -n "$pid" ] && ! kill -0 $pid 2>/dev/null; then break; fi
            sleep 0.5; i=$((i+1))
        done
        if grep -q '^done' "$log" 2>/dev/null; then echo "run $r: done"
        else
            crashed=$((crashed+1)); echo "run $r: stopped short (crashed or hung) after: $(tail -1 "$log" 2>/dev/null | cut -c1-160)"
            [ -n "$pid" ] && kill $pid 2>/dev/null
        fi
    done
    rm -rf '{remote_dir}'
    echo "crashed $crashed of {runs} runs"
    [ $crashed -eq 0 ]
    """])
    if p.returncode != 0:
        raise Failure("the app crashed in the stress walk")


def main():
    args = sys.argv[1:]
    if not args:
        print(__doc__.strip())
        sys.exit(64)
    cmd = args[0]
    try:
        if cmd == "build":
            debug_only = "--debug-only" in args[1:]
            build(debug_only=debug_only)
        elif cmd == "test":
            test()
        elif cmd == "stress":
            rest = args[1:]
            more = " ".join(rest[rest.index("--") + 1:]) if "--" in rest else ""
            numbers = [int(a) for a in (rest[: rest.index("--")] if "--" in rest else rest)]
            stress(*numbers[:2], more=more)
        elif cmd == "preview-shot":
            look = args[1] if len(args) > 1 else "light"
            preview_shot(look, extras="all" in args[2:])
        else:
            print(__doc__.strip())
            sys.exit(64)
    except Failure as e:
        print(f"error: {e}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
