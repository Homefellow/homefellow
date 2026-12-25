#!/usr/bin/env python3
"""Test builds of the apps for real devices, for trying Homefellow before it is in any store.

    python3 tools/harness/device.py list
        The devices the build Mac sees (paired iPhones and iPads), and whether each is ready.
    python3 tools/harness/device.py ios [--device <name or id>] [--no-build]
        Builds the iPhone and iPad app on the build Mac for that device (the only ready one when not named), signed
        automatically by the Mac's "Apple Development" team, installs it with `xcrun devicectl` and opens it. The
        device must be unlocked to install. --no-build installs and opens what was built last.
    python3 tools/harness/device.py mac
        Builds the Mac app (Release, Apple silicon, signed ad hoc) into out/device/Homefellow-mac.zip.
    python3 tools/harness/device.py android [--skip-core]
        Builds an installable APK (the debug variant, debug-signed) into out/device/Homefellow-android.apk and checks
        it carries the core for arm64 phones. --skip-core uses the core already built (Gradle's -PskipCore).
    python3 tools/harness/device.py site [folder]
        Writes a page with the downloads, a QR code for the APK, the build's commit and date and the install steps,
        with the APK and the Mac zip beside it (default out/parity/site/try).
    python3 tools/harness/device.py prune
        Removes this harness's Rust and Xcode caches on the build Mac (the next build starts cold).

Every Apple build is the app under an identifier of its own, org.homefellow.app.dev, so no team but the one they
belong to ever registers the real ones; it carries no share extension, app group, iCloud or associated domains
(tools/harness/device/). The signing team is found on the build Mac each run and never written down.

Environment:
    HF_MAILBOX_ADDRESS       the mailbox the builds start households at (required, https)
    HF_BUILD_LABEL           the label About shows beside the version (default "staging" when the mailbox's address
                             says staging, else none)
    HF_MODEL_BASE_URL        where Ask's models download from (default: the apps' own)
    HF_WAKE_RELAY            optional, iPhone and iPad: the wake relay the app registers with (https). The build is
                             then signed with development push (ios-dev-push.xcconfig): automatic signing turns on Push
                             Notifications for the team's org.homefellow.app.dev App ID, and the phone gets sandbox
                             tokens. The relay must serve the org.homefellow.app.dev topic and hold a push key from
                             the same team (services/wake/DEPLOY.md)
    HOMEFELLOW_IOS_HOST      SSH host for the build Mac (required for list, ios, mac, prune)
    HOMEFELLOW_DEVICE_DIR    this harness's folder on the Mac, under its home folder (Development/hf-device), apart
                             from every simulator build folder
"""

import argparse
import datetime
import html
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

from apple_sync import mirror

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = HERE / "out" / "device"
HOST = os.environ.get("HOMEFELLOW_IOS_HOST", "").strip()
DIR = os.environ.get("HOMEFELLOW_DEVICE_DIR", "Development/hf-device").strip().rstrip("/")
BUNDLE = "org.homefellow.app.dev"
INFO = OUT / "builds.json"

ONE_TIME_IOS = """
On the iPhone or iPad, once:
  1. Plugged in, unlock it and tap Trust when it asks "Trust This Computer?", then enter its passcode.
  2. Settings > Privacy & Security > Developer Mode: turn it on, let it restart, and tap Turn On after.
  3. The first time Homefellow is opened it says "Untrusted Developer": Settings > General > VPN & Device
     Management, tap the Apple Development entry under Developer App, then Trust.
It stops opening when its profile expires: after 7 days for a free team, a year for a paid one (the build prints
the date). Plug the device in and run this again; the family on it stays.
"""


class Failure(Exception):
    pass


def safe(value):
    """Only values made of these characters are put in a command the Mac's shell reads."""
    if value and not re.fullmatch(r"[A-Za-z0-9._:/~-]+", value):
        raise Failure(f"a value holds characters this script won't pass to the Mac: {value!r}")
    return value


def require_host():
    if not HOST:
        raise Failure("set HOMEFELLOW_IOS_HOST to the SSH host of your build Mac")
    safe(HOST)
    safe(DIR)
    return HOST


def mac(script, check=True, capture=True, timeout=None):
    p = subprocess.run(["ssh", "-o", "BatchMode=yes", require_host(), script],
                       capture_output=capture, text=True, timeout=timeout)
    if check and p.returncode != 0:
        raise Failure(f"on the Mac, exited {p.returncode}: {(p.stderr or '').strip()[-2000:]}")
    return p.stdout if capture else ""


def build_env():
    mailbox = os.environ.get("HF_MAILBOX_ADDRESS", "").strip().rstrip("/")
    if not re.fullmatch(r"https://[A-Za-z0-9.-]+(:[0-9]+)?", mailbox):
        raise Failure("set HF_MAILBOX_ADDRESS to the mailbox the builds use (https://...)")
    label = os.environ.get("HF_BUILD_LABEL")
    if label is None:
        label = "staging" if "staging" in mailbox else ""
    if not re.fullmatch(r"[a-z0-9-]{0,20}", label):
        raise Failure("HF_BUILD_LABEL must be a short lowercase word")
    voice = os.environ.get("HOMEFELLOW_VOICE_LOCAL") or "0"
    if voice not in ("0", "1"):
        raise Failure("HOMEFELLOW_VOICE_LOCAL must be 0 or 1")
    env = {"HF_MAILBOX_ADDRESS": mailbox, "HF_BUILD_LABEL": label, "HOMEFELLOW_VOICE_LOCAL": voice,
           "HF_DEVICE_BUILD_NUMBER": datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%d%H%M")}
    if "HF_MODEL_BASE_URL" in os.environ:
        env["HF_MODEL_BASE_URL"] = os.environ["HF_MODEL_BASE_URL"].strip().rstrip("/")
    relay = os.environ.get("HF_WAKE_RELAY", "").strip().rstrip("/")
    if relay:
        if not re.fullmatch(r"https://[A-Za-z0-9.-]+(:[0-9]+)?", relay):
            raise Failure("HF_WAKE_RELAY must be the relay's https origin, or unset")
        env["HF_WAKE_RELAY"] = relay
    for v in env.values():
        safe(v)
    return env


def revision():
    commit = subprocess.run(["git", "-C", str(ROOT), "rev-parse", "HEAD"], capture_output=True, text=True,
                            check=True).stdout.strip()
    dirty = bool(subprocess.run(["git", "-C", str(ROOT), "status", "--porcelain", "--", "apps", "crates", "assets",
                                 "Cargo.toml", "Cargo.lock", "vendor", "tools/harness/device",
                                 "tools/harness/apple-sync.exclude", "tools/harness/apple_sync.py", "tools/harness/device.py"],
                                capture_output=True, text=True).stdout.strip())
    return commit, dirty


def record(platform, file, env):
    """Notes what was built, for the page: the commit, whether it had changes not committed, when, which service."""
    OUT.mkdir(parents=True, exist_ok=True)
    info = json.loads(INFO.read_text()) if INFO.exists() else {}
    commit, dirty = revision()
    info[platform] = {"file": file, "commit": commit, "dirty": dirty,
                      "built": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d %H:%M UTC"),
                      "label": env["HF_BUILD_LABEL"], "build": env["HF_DEVICE_BUILD_NUMBER"]}
    INFO.write_text(json.dumps(info, indent=2) + "\n")


def sync():
    host = require_host()
    mirror(host, DIR)


def devices():
    """The devices devicectl knows, as dicts with name, id, udid, model, os, state and ready."""
    out = mac("f=$(mktemp); xcrun devicectl list devices --quiet --json-output \"$f\" >/dev/null 2>&1; cat \"$f\"; rm -f \"$f\"")
    found = []
    for d in json.loads(out or "{}").get("result", {}).get("devices", []):
        hw, props, conn = d.get("hardwareProperties", {}), d.get("deviceProperties", {}), d.get("connectionProperties", {})
        paired = conn.get("pairingState") == "paired"
        reachable = conn.get("tunnelState") not in (None, "unavailable")
        found.append({"name": props.get("name", "?"), "id": d.get("identifier", ""), "udid": hw.get("udid", ""),
                      "model": hw.get("marketingName") or hw.get("productType", ""),
                      "os": props.get("osVersionNumber", ""), "ready": paired and reachable,
                      "state": ("ready" if paired and reachable else "paired, not connected" if paired else "not paired"),
                      "developer_mode": props.get("developerModeStatus", "")})
    return found


def cmd_list(_):
    found = devices()
    if not found:
        print("The Mac sees no devices. Plug one in, unlock it and tap Trust.")
        return
    for d in found:
        dev = f", Developer Mode {d['developer_mode']}" if d["developer_mode"] else ""
        print(f"{d['name']}  ({d['model']}, iOS {d['os'] or '?'})  {d['state']}{dev}\n    id {d['id']}")


def pick(found, wanted):
    if wanted:
        w = wanted.lower()
        match = [d for d in found if w in (d["name"].lower(), d["id"].lower(), d["udid"].lower())]
        if not match:
            raise Failure(f"no device named {wanted!r}; `device.py list` shows them")
        return match[0]
    ready = [d for d in found if d["ready"]]
    if len(ready) != 1:
        names = ", ".join(d["name"] for d in ready) or "none"
        raise Failure(f"name the device with --device (ready: {names})")
    return ready[0]


def team():
    """The team of the Mac's "Apple Development" identity: the OU of its certificate. Never written down."""
    out = mac(r"""name=$(security find-identity -v -p codesigning | awk -F'"' '/"Apple Development: /{print $2; exit}')
[ -n "$name" ] || exit 3
security find-certificate -c "$name" -p | openssl x509 -noout -subject""", check=False)
    m = re.search(r"OU\s*=\s*([A-Z0-9]{10})", out)
    if not m:
        raise Failure("the Mac has no \"Apple Development\" identity: sign in to Xcode > Settings > Accounts with an "
                      "Apple Account, then Manage Certificates > + > Apple Development")
    return m.group(1)


def on_device(d, command, rest):
    """Runs a devicectl command for the device; a locked device is said as such."""
    p = subprocess.run(["ssh", "-o", "BatchMode=yes", require_host(),
                        f"xcrun devicectl device {command} --device {safe(d['id'])} {rest}"],
                       capture_output=True, text=True)
    if p.returncode != 0:
        text = p.stdout + p.stderr
        if "DeviceLocked" in text or "device is locked" in text:
            raise Failure(f"{d['name']} is locked: unlock it (and keep it unlocked a moment), then run "
                          "`device.py ios --no-build` to install what was built")
        print(ONE_TIME_IOS)
        lines = [line.strip() for line in text.splitlines() if "ERROR" in line] or text.strip().splitlines()[-1:]
        raise Failure(f"devicectl device {command} failed: {lines[0] if lines else '?'}")
    return p.stdout


def cmd_ios(args):
    env = build_env()
    d = pick(devices(), args.device)
    if not d["ready"]:
        raise Failure(f"{d['name']} is {d['state']}: plug it in, unlock it and tap Trust")
    print(f"device: {d['name']} ({d['model']})")
    app = f"{DIR}/build/ios/Build/Products/Release-iphoneos/Homefellow.app"
    if args.no_build:
        mac(f"test -d {app}")
    else:
        t = team()
        print("signing: the Mac's Apple Development team (found just now)")
        sync()
        exports = " ".join(f"{k}={shlex.quote(v)}" for k, v in env.items())
        p = subprocess.run(["ssh", "-o", "BatchMode=yes", require_host(),
                            f"cd {DIR} && {exports} bash tools/harness/device/gui-run.sh "
                            f"bash tools/harness/device/mac-build.sh ios {safe(d['udid'])} {t}"])
        if p.returncode != 0:
            raise Failure("the iOS device build failed (above). If signing failed, check Xcode on the Mac is signed in "
                          "(Settings > Accounts) and someone is logged in at the Mac")
        record("ios", "", env)
    print(f"== install on {d['name']}")
    on_device(d, "install app", app)
    print("== open it")
    try:
        on_device(d, "process launch", f"--terminate-existing {BUNDLE}")
    except Failure as e:
        print(ONE_TIME_IOS)
        raise Failure(f"installed, but it didn't open ({e}). If it says the developer isn't trusted, do step 3 above; "
                      "then open Homefellow from the Home Screen")
    print(f"Homefellow ({BUNDLE}) is installed on {d['name']} and open.")
    print(ONE_TIME_IOS)


def cmd_mac(_):
    env = build_env()
    sync()
    exports = " ".join(f"{k}={shlex.quote(v)}" for k, v in env.items())
    p = subprocess.run(["ssh", "-o", "BatchMode=yes", require_host(),
                        f"cd {DIR} && {exports} bash tools/harness/device/mac-build.sh mac"])
    if p.returncode != 0:
        raise Failure("the Mac build failed (above)")
    OUT.mkdir(parents=True, exist_ok=True)
    subprocess.run(["rsync", "-a", f"{require_host()}:{DIR}/device-out/Homefellow-mac.zip", f"{OUT}/"], check=True)
    record("mac", "Homefellow-mac.zip", env)
    print(f"saved {OUT / 'Homefellow-mac.zip'}")


def cmd_android(args):
    env = build_env()
    android = ROOT / "apps" / "android"
    gradle = ["./gradlew", "--console=plain", ":app:assembleDebug",
              f"-PHF_MAILBOX_ADDRESS={env['HF_MAILBOX_ADDRESS']}", f"-PHF_BUILD_LABEL={env['HF_BUILD_LABEL']}",
              # The UTC hour, as release builds number theirs, so a newer copy always installs over an older one.
              f"-PHF_VERSION_CODE={env['HF_DEVICE_BUILD_NUMBER'][:10]}"]
    if "HF_MODEL_BASE_URL" in env:
        gradle.append(f"-PHF_MODEL_BASE_URL={env['HF_MODEL_BASE_URL']}")
    if args.skip_core:
        gradle.append("-PskipCore")
    print("== " + " ".join(gradle[2:]))
    run_env = dict(os.environ)
    if not run_env.get("ANDROID_HOME") and (Path.home() / "Android" / "Sdk").is_dir():
        run_env["ANDROID_HOME"] = str(Path.home() / "Android" / "Sdk")
    run_env["PATH"] = f"{Path.home() / '.cargo' / 'bin'}:{run_env.get('PATH', '')}"
    if subprocess.run(gradle, cwd=android, env=run_env).returncode != 0:
        raise Failure("the Android build failed (above)")
    apk = android / "app" / "build" / "outputs" / "apk" / "debug" / "app-debug.apk"
    with zipfile.ZipFile(apk) as z:
        names = set(z.namelist())
        for lib in ("lib/arm64-v8a/libhomefellow_ffi.so", "lib/arm64-v8a/libc++_shared.so"):
            if lib not in names:
                raise Failure(f"the APK lacks {lib}: it won't run on a phone")
        size = z.getinfo("lib/arm64-v8a/libhomefellow_ffi.so").file_size
    print(f"checked: the core for arm64 phones is in the APK ({size // 1_000_000} MB)")
    OUT.mkdir(parents=True, exist_ok=True)
    shutil.copy2(apk, OUT / "Homefellow-android.apk")
    record("android", "Homefellow-android.apk", env)
    print(f"saved {OUT / 'Homefellow-android.apk'}")


def cmd_prune(_):
    sync()
    print(mac(f"bash {DIR}/tools/harness/device/mac-build.sh prune").strip())


def qr_svg(text):
    """A QR code as SVG: with the qrcode package when it's there, else none (the link is on the page anyway)."""
    try:
        import qrcode
        import qrcode.image.svg
    except ImportError:
        return ""
    q = qrcode.QRCode(border=2, error_correction=qrcode.constants.ERROR_CORRECT_M)
    q.add_data(text)
    q.make(fit=True)
    m = q.get_matrix()
    n = len(m)
    path = "".join(f"M{x},{y}h1v1h-1z" for y, row in enumerate(m) for x, on in enumerate(row) if on)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" shape-rendering="crispEdges" '
            f'role="img" aria-label="QR code for the Android download"><rect width="{n}" height="{n}" fill="#fff"/>'
            f'<path d="{path}" fill="#14203A"/></svg>')


def tailscale_addr():
    try:
        p = subprocess.run(["tailscale", "ip", "-4"], capture_output=True, text=True, timeout=3)
        return p.stdout.split()[0] if p.returncode == 0 and p.stdout.split() else ""
    except OSError:
        return ""


PAGE = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="robots" content="noindex">
<link rel="icon" href="data:,">
<title>Try Homefellow</title>
<style>
@font-face {{ font-family: "Gloock"; src: url("../gloock-400.woff2") format("woff2"); font-display: swap; }}
@font-face {{ font-family: "Onest"; src: url("../onest-var.woff2") format("woff2"); font-weight: 100 900; font-display: swap; }}
:root {{ --ink: #14203A; --ink2: #5A6275; --ink3: #8C92A1; --hairline: rgba(20, 32, 58, .13);
  --sheet: #FFFDF7; --paper: #F5F0E4; --row: #FFFFFF; --sun: #FFD766; }}
@media (prefers-color-scheme: dark) {{ :root {{ --ink: #FFF6E5; --ink2: rgba(255, 246, 229, .68);
  --ink3: rgba(255, 246, 229, .45); --hairline: rgba(255, 246, 229, .14); --sheet: #14203A; --paper: #10173A;
  --row: #1C2A4A; }} }}
* {{ box-sizing: border-box; }}
html {{ background: var(--paper); color: var(--ink); font: 16px/24px "Onest", system-ui, sans-serif; }}
body {{ margin: 0; }}
.bar {{ background: var(--sheet); border-bottom: 1px solid var(--hairline); padding: 16px 20px; }}
h1 {{ font: 400 30px/36px "Gloock", Georgia, serif; margin: 0; }}
.bar p {{ margin: 4px 0 0; color: var(--ink2); }}
main {{ max-width: 760px; margin: 0 auto; padding: 8px 20px 96px; }}
.note {{ background: var(--sheet); border: 1px solid var(--hairline); border-left: 4px solid var(--sun);
  border-radius: 12px; padding: 12px 16px; margin: 24px 0 0; }}
section {{ background: var(--row); border: 1px solid var(--hairline); border-radius: 16px; padding: 20px; margin: 20px 0 0; }}
h2 {{ font: 600 20px/26px "Onest", system-ui, sans-serif; margin: 0 0 4px; }}
.meta {{ color: var(--ink3); font-size: 14px; line-height: 20px; margin: 0 0 12px; }}
ol {{ margin: 12px 0 0; padding-left: 22px; }}
li {{ margin: 6px 0; }}
.get {{ display: flex; flex-wrap: wrap; gap: 20px; align-items: center; }}
.button {{ display: inline-block; background: var(--ink); color: var(--sheet); text-decoration: none; font-weight: 600;
  border-radius: 999px; padding: 10px 22px; }}
.qr {{ width: 168px; height: 168px; border-radius: 10px; overflow: hidden; border: 1px solid var(--hairline); }}
.qr svg {{ display: block; width: 100%; height: 100%; }}
.small {{ color: var(--ink2); font-size: 14px; line-height: 20px; }}
b {{ font-weight: 600; }}
footer {{ color: var(--ink3); font-size: 13px; line-height: 18px; margin: 32px 0 0; }}
</style>
</head>
<body>
<div class="bar">
  <h1>Try Homefellow</h1>
  <p>Early test copies for your own iPhone, iPad, Mac and Android phone.</p>
</div>
<main>
<p class="note"><b>These are test copies.</b> They use Homefellow's test service, so the family you set up in them is
real and works across your devices, but it's for trying things out: it may be cleared when the test service is reset,
and it won't carry over to the finished app. Not in these copies yet: automatic backups to iCloud, and on iPhone and
iPad, sharing photos to Homefellow from other apps.</p>
{sections}
<footer>Built from commit {commit} on {date}.{dirty} Rebuild with <code>python3 tools/harness/device.py</code>.</footer>
</main>
</body>
</html>
"""


def cmd_site(args):
    folder = Path(args.folder).resolve() if args.folder else HERE / "out" / "parity" / "site" / "try"
    folder.mkdir(parents=True, exist_ok=True)
    info = json.loads(INFO.read_text()) if INFO.exists() else {}
    if not info:
        raise Failure("nothing built yet: run device.py android, mac or ios first")
    for platform in ("android", "mac"):
        f = info.get(platform, {}).get("file")
        if f and (OUT / f).exists():
            shutil.copy2(OUT / f, folder / f)

    def meta(platform):
        i = info.get(platform)
        if not i:
            return '<p class="meta">Not built yet.</p>'
        label = f" ({i['label']})" if i.get("label") else ""
        return (f'<p class="meta">Version 0.1.0{html.escape(label)}, built {html.escape(i["built"])} from '
                f'{i["commit"][:8]}{" with changes not yet committed" if i.get("dirty") else ""}.</p>')

    addr = tailscale_addr()
    port = args.port
    base = f"http://{addr}:{port}/try/" if addr else ""
    apk_url = base + "Homefellow-android.apk"
    qr = qr_svg(apk_url) if base and "android" in info else ""
    sections = []
    sections.append(f"""<section>
<h2>Android phone or tablet</h2>
{meta("android")}
<div class="get">
  <a class="button" href="Homefellow-android.apk" download>Download for Android</a>
  {f'<div class="qr">{qr}</div><p class="small">Or point the phone&rsquo;s camera at this code.<br>The phone needs to be on Tailscale to open it.</p>' if qr else ''}
</div>
<ol>
  <li>On the phone, tap <b>Download for Android</b> (or scan the code), then open the file when it finishes.</li>
  <li>If it says the browser isn&rsquo;t allowed to install apps, tap <b>Settings</b>, turn on <b>Allow from this source</b>, and go back.</li>
  <li>Tap <b>Install</b>. If Play Protect asks about an unknown app, tap <b>More details</b>, then <b>Install anyway</b>.</li>
  <li>Open <b>Homefellow</b> from your apps.</li>
</ol>
<p class="small">A newer test copy installs over this one and keeps your family.</p>
</section>""")
    sections.append(f"""<section>
<h2>Mac</h2>
{meta("mac")}
<div class="get"><a class="button" href="Homefellow-mac.zip" download>Download for Mac</a>
<p class="small">For Macs with Apple silicon (M1 or newer), macOS 15 or later.</p></div>
<ol>
  <li>Download it, open the <b>Downloads</b> folder and double-click <b>Homefellow-mac.zip</b>.</li>
  <li>Drag <b>Homefellow</b> into <b>Applications</b>.</li>
  <li>Open it. The first time, your Mac says it can&rsquo;t check it for harmful software: click <b>Done</b>.</li>
  <li>Open <b>System Settings</b>, then <b>Privacy &amp; Security</b>. Scroll down to the line about Homefellow and click
    <b>Open Anyway</b>, then enter your Mac&rsquo;s password.</li>
  <li>From then on it opens like any other app.</li>
</ol>
<p class="small">The Mac asks once again after you install a newer copy. If it asks for your password to let Homefellow
use its keychain, choose <b>Always Allow</b>.</p>
</section>""")
    sections.append(f"""<section>
<h2>iPhone and iPad</h2>
{meta("ios")}
<p>Apple only lets test copies onto an iPhone or iPad straight from the build computer, so this one is installed for you.
Plug the iPhone or iPad into the build Mac and ask for it. The first time:</p>
<ol>
  <li>Unlock it. When it asks <b>Trust This Computer?</b>, tap <b>Trust</b> and enter your passcode.</li>
  <li>Open <b>Settings</b>, then <b>Privacy &amp; Security</b>, then <b>Developer Mode</b>. Turn it on. It restarts; after,
    tap <b>Turn On</b>.</li>
  <li>When Homefellow first opens it may say <b>Untrusted Developer</b>. Open <b>Settings</b>, then <b>General</b>, then
    <b>VPN &amp; Device Management</b>. Tap the Apple Development entry, then <b>Trust</b>.</li>
</ol>
<p class="small">A test copy on an iPhone or iPad stops opening after a while (a week with a free Apple account, a year
with a paid one). When it does, plug it in again for a fresh one: your family stays.</p>
</section>""")
    newest = max(info.values(), key=lambda i: i["built"])
    dirty = " Some copies include changes not yet committed." if any(i.get("dirty") for i in info.values()) else ""
    (folder / "index.html").write_text(PAGE.format(sections="\n".join(sections), commit=newest["commit"][:12],
                                                   date=html.escape(newest["built"]), dirty=dirty))
    print(f"wrote {folder / 'index.html'}" + (f"  ({base})" if base else ""))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("list").set_defaults(fn=cmd_list)
    p = sub.add_parser("ios")
    p.add_argument("--device", help="a device's name or id, as `list` shows")
    p.add_argument("--no-build", action="store_true", help="install and open what was built last")
    p.set_defaults(fn=cmd_ios)
    sub.add_parser("mac").set_defaults(fn=cmd_mac)
    p = sub.add_parser("android")
    p.add_argument("--skip-core", action="store_true", help="use the Rust core already built")
    p.set_defaults(fn=cmd_android)
    p = sub.add_parser("site")
    p.add_argument("folder", nargs="?")
    p.add_argument("--port", type=int, default=8799, help="the port the site is served on, for the QR code")
    p.set_defaults(fn=cmd_site)
    sub.add_parser("prune").set_defaults(fn=cmd_prune)
    args = ap.parse_args()
    try:
        args.fn(args)
    except Failure as e:
        print(f"error: {e}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
