#!/usr/bin/env python3
"""The iOS/iPadOS app (apps/ios) on its own simulator, HF-App: build it on a Mac, bring HF-App up, run tests,
and take screenshots of each place with the Riveras set up through the real core against a local mailbox, in
light and dark and at the largest text size.

    python3 tools/harness/app.py build [--debug-only|--release]
                                        sync to the Mac and run apps/ios/build.sh there
    python3 tools/harness/app.py up | down
                                        create (iPhone 17, or HOMEFELLOW_APP_DEVICE; newest iOS) and boot HF-App, or shut it down
    python3 tools/harness/app.py test   Debug-only build, then run the Swift tests (apps/ios/Tests, Screens/*/…Tests.swift)
    python3 tools/harness/app.py shots [place[,place] ...]
                                        fresh install, Riveras set up, a screenshot of each place

tools/harness/app-shots.sh builds, then takes the shots, then shuts the simulator down. Only that simulator is
touched; the mailbox (a free port, its own temporary folder) is stopped by its process id however the run ends.

Every place on the Mac and here comes from the environment, so several runs can go at once from several worktrees:

    HOMEFELLOW_IOS_HOST     SSH host for the build Mac (required)
    HOMEFELLOW_IOS_DIR      the build folder on the Mac, under its home folder (Development/homefellow-app-build)
    HOMEFELLOW_APP_SIM      the simulator's name; made if missing (HF-App)
    HOMEFELLOW_APP_DEVICE   the kind of device it's made as: a simctl device type, or ipad-11 / ipad-13 (iPhone 17)
    HOMEFELLOW_APP_TURNS    the ways it's turned for shots, comma-separated: portrait, landscape (portrait). With
                            more than portrait, each shot's name says which (light-landscape-today.png)
    HOMEFELLOW_APP_LOOKS    the looks taken, comma-separated: light, dark, light-largest (all three)
    HOMEFELLOW_APP_ARGS     launch switches added to every shot's launch, space-separated (none), such as
                            "-HFScreen YES" for the family screen
    HOMEFELLOW_APP_SHOTS    where the screenshots land here (tools/harness/out/app-shots)
    HOMEFELLOW_MAILBOX_TMP  the folder the mailbox's temporary folder is made in (the system's temporary folder)
    HOMEFELLOW_HARNESS_ADDR this machine's address as the simulator sees it (auto-detected via tailscale if unset)
"""

import os
import re
import subprocess
import sys
import time
from pathlib import Path

import hf
from apple_sync import mirror
from hf import Failure, mac

SIM = os.environ.get("HOMEFELLOW_APP_SIM", "HF-App")
BUNDLE = "org.homefellow.app"
APP = f"{hf.DIR}/apps/ios/build/Build/Products/Debug-iphonesimulator/Homefellow.app"
SHOTS = Path(os.environ.get("HOMEFELLOW_APP_SHOTS", str(hf.OUT / "app-shots"))).resolve()
# The places taken when none are named: the app opens any name its areas know (App/Places.swift).
DEFAULT_PLACES = ["today", "home", "ask", "settings", "newevent", "add", "gallery", "setup"]
# Light and dark; the default text size and the largest accessibility size.
ALL_LOOKS = {"light": ("light", "large"), "dark": ("dark", "large"), "light-largest": ("light", "accessibility-extra-extra-extra-large")}
LOOKS = [ALL_LOOKS[name] for name in os.environ.get("HOMEFELLOW_APP_LOOKS", "light,dark,light-largest").split(",") if name]
# The kind of device the simulator is made as: an iPhone 17 unless named.
DEVICES = {"ipad-11": "com.apple.CoreSimulator.SimDeviceType.iPad-Pro-11-inch-M5-12GB",
           "ipad-13": "com.apple.CoreSimulator.SimDeviceType.iPad-Pro-13-inch-M5-12GB"}
DEVICE = DEVICES.get(os.environ.get("HOMEFELLOW_APP_DEVICE", ""), os.environ.get("HOMEFELLOW_APP_DEVICE") or hf.DEVICE_TYPE)
# The ways the simulator is turned for shots, by a UI test (apps/ios/Turn), since simctl can't turn one.
TURNS = [t for t in os.environ.get("HOMEFELLOW_APP_TURNS", "portrait").split(",") if t]
EXTRA_ARGS = os.environ.get("HOMEFELLOW_APP_ARGS", "").split()


def build(debug_only=False):
    """Syncs the repository to the Mac and builds the iOS app there."""
    host = hf.require_host()
    voice = hf.local_voice()
    mirror(host, hf.DIR)
    flag = " --debug-only" if debug_only else ""
    p = subprocess.run(["ssh", "-o", "BatchMode=yes", host,
                        f"HOMEFELLOW_VOICE_LOCAL={voice} sh {hf.DIR}/apps/ios/build.sh{flag}"])
    if p.returncode != 0:
        raise Failure("the app's build failed")


def udid():
    """HF-App's id; refuses to guess if the name is missing or taken twice."""
    matches = hf.devices().get(SIM, [])
    if len(matches) != 1:
        raise Failure(f"expected one simulator named {SIM}, found {len(matches)}; run tools/harness/app.py up")
    return matches[0]["udid"]


def up():
    """Creates HF-App if missing and boots it."""
    if SIM not in hf.devices():
        mac(f"xcrun simctl create {SIM} {DEVICE} {hf.newest_ios_runtime()}")
    mac(f"xcrun simctl bootstatus {udid()} -b >/dev/null")
    print(f"{SIM} up")


def down():
    """Shuts HF-App down, and nothing else."""
    for d in hf.devices().get(SIM, []):
        if d["state"] != "Shutdown":
            mac(f"xcrun simctl shutdown {d['udid']}")
    print(f"{SIM} down")


def test():
    """Syncs and builds (Debug-only), then runs the Swift tests on the simulator (in the app's own build folder).

    It builds first because the tests run from the Mac's copy: without the sync they pass against whatever
    was built there last, which may not hold the tests or the code just written. Run `app.py build --release`
    to also check that Release strips debug-only flags."""
    host = hf.require_host()
    build(debug_only=True)
    up()
    p = subprocess.run(["ssh", "-o", "BatchMode=yes", host,
                        f"cd {hf.DIR}/apps/ios && xcodebuild test -project Homefellow.xcodeproj -scheme Homefellow "
                        f"-destination 'platform=iOS Simulator,id={udid()}' -derivedDataPath build 2>&1 "
                        f"| grep -E \"Test Case .*(passed|failed)|Executed|error:|TEST (SUCCEEDED|FAILED)\" | tail -60"],
                       capture_output=True, text=True)
    print(p.stdout)
    if "** TEST SUCCEEDED **" not in p.stdout:
        raise Failure("the Swift tests failed")
    print("the Swift tests passed")


def launch(u, *args):
    """Launches the app afresh (terminating it first) with launch arguments."""
    quoted = " ".join(f"'{a}'" for a in args)
    mac(f"xcrun simctl terminate {u} {BUNDLE} 2>/dev/null; xcrun simctl launch {u} {BUNDLE} {quoted} >/dev/null")


def wait_for_place(u, place, timeout=30):
    """Waits until the app says the place is on screen (debug builds write `place-shown` with its name in
    Application Support); fails loudly if it never does, so a launch screen is never saved as a page."""
    host = hf.require_host()
    marker = f"{mac(f'xcrun simctl get_app_container {u} {BUNDLE} data').strip()}/Library/Application Support/place-shown"
    for _ in range(timeout * 2):
        p = subprocess.run(["ssh", "-o", "BatchMode=yes", host, f"cat '{marker}' 2>/dev/null"], capture_output=True, text=True)
        if p.stdout.strip() == place:
            return
        time.sleep(0.5)
    raise Failure(f"the place {place} never came on screen")


def clear_place(u):
    """Removes the last place's mark before the next launch."""
    container = mac(f"xcrun simctl get_app_container {u} {BUNDLE} data").strip()
    mac(f"rm -f '{container}/Library/Application Support/place-shown'", check=False)


def wait_for_seed(u, timeout=90):
    """Waits until the app says the Riveras are set up (it writes `seeded` in Application Support)."""
    host = hf.require_host()
    container = mac(f"xcrun simctl get_app_container {u} {BUNDLE} data").strip()
    for _ in range(timeout * 2):
        if subprocess.run(["ssh", "-o", "BatchMode=yes", host, f"test -f '{container}/Library/Application Support/seeded'"]).returncode == 0:
            return
        time.sleep(0.5)
    raise Failure("the Riveras weren't set up in time")


def turn_to(u, way):
    """Turns the simulator portrait or landscape with the Turn scheme's UI test; it stays turned after."""
    host = hf.require_host()
    test = {"portrait": "testPortrait", "landscape": "testLandscape"}[way]
    p = subprocess.run(["ssh", "-o", "BatchMode=yes", host,
                        f"cd {hf.DIR}/apps/ios && xcodebuild test -project Homefellow.xcodeproj -scheme Turn "
                        f"-destination 'platform=iOS Simulator,id={u}' -derivedDataPath build "
                        f"-only-testing:HomefellowTurn/Turn/{test} 2>&1 | tail -3"], capture_output=True, text=True)
    if "TEST SUCCEEDED" not in p.stdout:
        raise Failure(f"couldn't turn the simulator {way}: {p.stdout.strip()}")
    print(f"     turned {way}")


def shots(places):
    """Fresh install, the Riveras set up through the real core, then a screenshot of each place in each look."""
    host = hf.require_host()
    if subprocess.run(["ssh", "-o", "BatchMode=yes", host, f"test -d {APP}"]).returncode != 0:
        raise Failure(f"no app at {host}:{APP}; run tools/harness/app.py build")
    hf.build_here()
    mailbox = hf.MailboxServer()
    try:
        up()
        u = udid()
        mac(f"xcrun simctl terminate {u} {BUNDLE}; xcrun simctl uninstall {u} {BUNDLE}", check=False)
        mac(f"xcrun simctl install {u} {APP}")
        # Calendar access granted beforehand, so nothing is tapped; reminders are left to ask.
        mac(f"xcrun simctl privacy {u} grant calendar {BUNDLE}", check=False)
        mac(f"xcrun simctl ui {u} appearance light; xcrun simctl ui {u} content_size large")
        mac(f"xcrun simctl status_bar {u} override --time 9:41 --batteryState charged --batteryLevel 100", check=False)
        launch(u, "-HFSeedMailbox", mailbox.url, "-HFPlace", "today", *EXTRA_ARGS)
        wait_for_seed(u)
        print("     the Riveras are set up")
        remote = f"{hf.DIR}/tools/harness/out/app-shots-{SIM}"
        mac(f"rm -rf {remote} && mkdir -p {remote}")
        taken = []
        for turn in TURNS:
            if TURNS != ["portrait"]:
                turn_to(u, turn)
            for appearance, size in LOOKS:
                mac(f"xcrun simctl ui {u} appearance {appearance}; xcrun simctl ui {u} content_size {size}")
                look = f"{appearance}{'-largest' if size.startswith('accessibility') else ''}"
                for place in places:
                    # Stop the app before clearing its mark: the launch that set the Riveras up (or the last place)
                    # could otherwise write its own mark after it was cleared, and a launch screen be saved as the page.
                    mac(f"xcrun simctl terminate {u} {BUNDLE} 2>/dev/null", check=False)
                    clear_place(u)
                    launch(u, "-HFPlace", place, *EXTRA_ARGS)
                    wait_for_place(u, place)
                    name = f"{look}-{turn}-{place}.png" if TURNS != ["portrait"] else f"{look}-{place}.png"
                    mac(f"xcrun simctl io {u} screenshot --type=png {remote}/{name} >/dev/null 2>&1")
                    if turn == "landscape":
                        # The shot comes in the device's own upright frame: turned back so it reads.
                        mac(f"sips -r 270 {remote}/{name} >/dev/null")
                    taken.append(name)
                    print(f"     {name}")
        if TURNS != ["portrait"]:
            turn_to(u, "portrait")
        mac(f"xcrun simctl ui {u} appearance light; xcrun simctl ui {u} content_size large; xcrun simctl status_bar {u} clear", check=False)
        mac(f"xcrun simctl terminate {u} {BUNDLE}", check=False)
        SHOTS.mkdir(parents=True, exist_ok=True)
        for old in SHOTS.glob("*.png"):
            old.unlink()
        subprocess.run(["rsync", "-a", f"{host}:{remote}/", f"{SHOTS}/"], check=True)
        print(f"{len(taken)} screenshots in {SHOTS}")
    finally:
        mailbox.stop()


def main(argv):
    hf.stop_on_signals()
    try:
        match argv:
            case ["build"]:
                build(debug_only=False)
            case ["build", "--debug-only"]:
                build(debug_only=True)
            case ["build", "--release"]:
                build(debug_only=False)
            case ["up"]:
                up()
            case ["test"]:
                try:
                    test()
                finally:
                    down()
            case ["down"]:
                down()
            case ["shots", *names]:
                places = [p for n in names for p in n.split(",") if p]
                bad = [p for p in places if not re.fullmatch(r"[a-z0-9-]+", p)]
                if bad:
                    raise Failure(f"a place's name is lower-case letters, digits and hyphens: {bad}")
                shots(places or DEFAULT_PLACES)
            case _:
                print(__doc__, file=sys.stderr)
                return 2
    except Failure as e:
        print(f"error: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
