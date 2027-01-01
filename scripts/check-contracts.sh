#!/usr/bin/env bash
# Offline repository contract checks.
# Verifies:
#   1. Version sync across VERSION, Cargo manifests, iOS project.yml, and Android build.gradle.kts
#   2. Iroh pin sync across services/relay/relay.pins, crates/near, crates/mailbox-client, crates/node, and services/relay/check
#   3. Ask model manifest (assets/lists/models.json) schema validity and runtime SOT enforcement
#   4. Public-repo leak guard across all tracked files
#   5. Cloudflare deploy wrangler configs do not enable test-hooks or weaken privacy defaults
#   6. Cross-repo tool pins stay synchronized (worker-build, Android NDK, wrangler)
#   7. Design tokens (assets/design/tokens.json) match every app's design layer
#      (colours, type, space, motion, the waiting sun and the one-device-pixel hairline)
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

python3 -I -B -m unittest discover -s scripts/contracts -p "test_*.py"
python3 -IB tools/verification/mutations/test_mutations.py
python3 -IB tools/verification/qa/test_qa.py
python3 -IB tools/verification/impact/test_shadow.py
python3 -IB tools/verification/learning/test_learn.py
python3 -IB tools/verification/throughput/test_throughput.py
python3 -IB tools/verification/test_verify.py
RUSTUP_AUTO_INSTALL=0 python3 -IB scripts/contracts/dependencies.py
python3 -I scripts/contracts/clients.py
python3 -IB scripts/contracts/inventory.py
python3 -IB scripts/contracts/wire.py
python3 -I scripts/contracts/limits.py
python3 -IB scripts/contracts/design.py
python3 -IB scripts/contracts/terms.py
python3 -I scripts/contracts/apps.py
python3 -I scripts/contracts/household.py
python3 -IB scripts/contracts/hygiene.py

python3 -I - <<'PY'
import json
import pathlib
import re
import subprocess
import sys

root = pathlib.Path.cwd()
failures: list[str] = []


def fail(msg: str) -> None:
    failures.append(msg)


def read_text(rel: str) -> str:
    path = root / rel
    if not path.is_file():
        fail(f"missing required file: {rel}")
        return ""
    return path.read_text(encoding="utf-8")


def extract_toml_section_value(text: str, section: str, key: str) -> str | None:
    in_section = False
    for raw_line in text.splitlines():
        line = raw_line.split("#", 1)[0].strip()
        if not line:
            continue
        if line.startswith("[") and line.endswith("]"):
            in_section = line == f"[{section}]"
            continue
        if in_section:
            m = re.match(rf'^{re.escape(key)}\s*=\s*"([^"]+)"\s*$', line)
            if m:
                return m.group(1)
    return None


# ---------------------------------------------------------------------------
# 1. Version sync
# ---------------------------------------------------------------------------
version_text = read_text("VERSION").strip()
if not re.match(r"^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$", version_text):
    fail(f"VERSION is not valid SemVer: {version_text!r}")

version_checks: list[tuple[str, str | None]] = [
    ("Cargo.toml ([workspace.package].version)", extract_toml_section_value(read_text("Cargo.toml"), "workspace.package", "version")),
    ("services/mailbox/Cargo.toml ([package].version)", extract_toml_section_value(read_text("services/mailbox/Cargo.toml"), "package", "version")),
    ("apps/web/Cargo.toml ([package].version)", extract_toml_section_value(read_text("apps/web/Cargo.toml"), "package", "version")),
    ("services/wake/Cargo.toml ([package].version)", extract_toml_section_value(read_text("services/wake/Cargo.toml"), "package", "version")),
    ("services/relay/check/Cargo.toml ([package].version)", extract_toml_section_value(read_text("services/relay/check/Cargo.toml"), "package", "version")),
]

ios_yml = read_text("apps/ios/project.yml")
ios_versions = re.findall(r'^\s*MARKETING_VERSION:\s*"([^"]+)"\s*$', ios_yml, re.MULTILINE)
if len(ios_versions) != 2:
    fail(f"version sync: expected 2 MARKETING_VERSION entries in apps/ios/project.yml (app + ShareExtension), found {len(ios_versions)}")
for idx, found in enumerate(ios_versions, 1):
    version_checks.append((f"apps/ios/project.yml (MARKETING_VERSION #{idx})", found))

macos_yml = read_text("apps/macos/project.yml")
m_macos = re.search(r'^\s*MARKETING_VERSION:\s*"([^"]+)"\s*$', macos_yml, re.MULTILINE)
version_checks.append(("apps/macos/project.yml (MARKETING_VERSION)", m_macos.group(1) if m_macos else None))

android_gradle = read_text("apps/android/app/build.gradle.kts")
core_inputs = re.search(r'val coreLibs = .*?listOf\(([^)]+)\)\.forEach', android_gradle, re.S)
if not core_inputs or '"commands"' not in core_inputs.group(1):
    fail("Android coreLibs must rebuild after changes to crates/commands")
m_android = re.search(r'^\s*val\s+defaultVersionName\s*=\s*"([^"]+)"\s*$', android_gradle, re.MULTILINE)
if not m_android:
    m_android = re.search(r'^\s*versionName\s*=\s*"([^"]+)"\s*$', android_gradle, re.MULTILINE)
version_checks.append(("apps/android/app/build.gradle.kts (defaultVersionName/versionName)", m_android.group(1) if m_android else None))

ha_addon = read_text("services/node/home-assistant-addon/config.yaml")
m_ha = re.search(r'^version:\s*"([^"]+)"\s*$', ha_addon, re.MULTILINE)
version_checks.append(("services/node/home-assistant-addon/config.yaml (version)", m_ha.group(1) if m_ha else None))

import plistlib
for priv_rel in (
    "apps/ios/Config/PrivacyInfo.xcprivacy",
    "apps/ios/ShareExtension/PrivacyInfo.xcprivacy",
    "apps/macos/Config/PrivacyInfo.xcprivacy",
):
    priv_path = root / priv_rel
    if not priv_path.is_file():
        fail(f"missing Apple privacy manifest: {priv_rel}")
    else:
        try:
            pl = plistlib.loads(priv_path.read_bytes())
            if pl.get("NSPrivacyTracking") is not False:
                fail(f"{priv_rel}: NSPrivacyTracking must be false")
        except Exception as exc:
            fail(f"{priv_rel}: invalid plist ({exc})")

for label, found in version_checks:
    if found is None:
        fail(f"version sync: could not parse version from {label}")
    elif found != version_text:
        fail(f"version sync: {label} is {found!r}, expected {version_text!r} (from VERSION)")

# ---------------------------------------------------------------------------
# 2. Iroh pin sync
# ---------------------------------------------------------------------------
relay_pins = read_text("services/relay/relay.pins")
m_pin = re.search(r'^\s*iroh_relay\s*=\s*"([^"]+)"\s*$', relay_pins, re.MULTILINE)
pin_ver = m_pin.group(1) if m_pin else None
if not pin_ver:
    fail("iroh pin sync: could not parse iroh_relay from services/relay/relay.pins")


def extract_iroh_pin(rel: str) -> list[str]:
    text = read_text(rel)
    found: list[str] = []
    for raw_line in text.splitlines():
        line = raw_line.split("#", 1)[0].strip()
        m_simple = re.match(r'^iroh\s*=\s*"=([^"]+)"\s*$', line)
        if m_simple:
            found.append(m_simple.group(1))
            continue
        m_table = re.match(r'^iroh\s*=\s*\{[^}]*version\s*=\s*"=([^"]+)"', line)
        if m_table:
            found.append(m_table.group(1))
    return found


for rel in (
    "crates/near/Cargo.toml",
    "crates/mailbox-client/Cargo.toml",
    "crates/node/Cargo.toml",
    "services/relay/check/Cargo.toml",
):
    pins = extract_iroh_pin(rel)
    if not pins:
        fail(f"iroh pin sync: could not parse pinned iroh version (=X.Y.Z) in {rel}")
    elif pin_ver:
        for v in pins:
            if v != pin_ver:
                fail(f"iroh pin sync: {rel} pins iroh={v!r}, expected {pin_ver!r} (from services/relay/relay.pins)")

# ---------------------------------------------------------------------------
# 3. Ask model manifest (assets/lists/models.json is the single source of truth)
# ---------------------------------------------------------------------------
models_raw = read_text("assets/lists/models.json")
try:
    models_data = json.loads(models_raw)
    models = models_data.get("models", [])
    if not models:
        fail("ask model manifest: assets/lists/models.json has no models")
except Exception as exc:
    fail(f"ask model manifest: failed to parse assets/lists/models.json: {exc}")
    models = []

seen_ids: set[str] = set()
seen_files: set[str] = set()
known_platforms = {"ios", "android", "macos"}
universal_recommended = 0
recommended_tiers: set[tuple[str, int]] = set()
for m in models:
    mid = m.get("id", "")
    mname = m.get("name", "")
    mfile = m.get("file", "")
    mbytes = m.get("bytes")
    msha = m.get("sha256", "")
    mmem = m.get("memory_needed")
    mplatforms = m.get("platforms")
    murl = m.get("url")
    if not mid or mid in seen_ids:
        fail(f"ask model manifest: missing or duplicate id {mid!r}")
    seen_ids.add(mid)
    if not mfile or not mfile.endswith(".gguf") or mfile in seen_files:
        fail(f"ask model manifest: invalid or duplicate .gguf file {mfile!r} ({mid})")
    seen_files.add(mfile)
    if not mname or not m.get("size_words") or not m.get("line") or not m.get("notice"):
        fail(f"ask model manifest: missing display text fields for {mid}")
    if not isinstance(mbytes, int) or mbytes <= 0 or not isinstance(mmem, int) or mmem <= 0:
        fail(f"ask model manifest: bytes and memory_needed must be positive integers for {mid}")
    if not re.fullmatch(r"[0-9a-f]{64}", msha):
        fail(f"ask model manifest: invalid sha256 for {mid}")
    if not isinstance(m.get("can_think"), bool) or not isinstance(m.get("recommended"), bool):
        fail(f"ask model manifest: can_think and recommended must be booleans for {mid}")
    if mplatforms is not None:
        if not isinstance(mplatforms, list) or not mplatforms or any(p not in known_platforms for p in mplatforms) or len(set(mplatforms)) != len(mplatforms):
            fail(f"ask model manifest: invalid platforms {mplatforms!r} for {mid}")
    if murl is not None:
        if not isinstance(murl, str) or not murl.startswith("https://") or any(ch.isspace() for ch in murl) or not murl.endswith(f"/{mfile}"):
            fail(f"ask model manifest: invalid url {murl!r} for {mid} (must be https://.../file)")
    if m.get("recommended") is True:
        target_platforms = mplatforms if mplatforms is not None else sorted(known_platforms)
        if mplatforms is None:
            universal_recommended += 1
        for plat in target_platforms:
            tier = (plat, mmem)
            if tier in recommended_tiers:
                fail(f"ask model manifest: ambiguous recommended tier ({plat}, {mmem}) for {mid}")
            recommended_tiers.add(tier)

if models and universal_recommended < 1:
    fail(f"ask model manifest: expected at least 1 universal recommended baseline model, found {universal_recommended}")

if "assets/lists/models.json" not in ios_yml:
    fail("ask model manifest: apps/ios/project.yml must bundle assets/lists/models.json")
if "assets/lists/models.json" not in macos_yml:
    fail("ask model manifest: apps/macos/project.yml must bundle assets/lists/models.json")

# 3b. Voice model manifest (assets/lists/voice_models.json)
voice_raw = read_text("assets/lists/voice_models.json")
try:
    voice_data = json.loads(voice_raw)
    voice_models = voice_data.get("models", [])
    if not voice_models:
        fail("voice model manifest: assets/lists/voice_models.json has no models")
except Exception as exc:
    fail(f"voice model manifest: failed to parse assets/lists/voice_models.json: {exc}")
    voice_models = []

v_seen_ids: set[str] = set()
v_seen_files: set[str] = set()
v_roles = {"vad", "kws", "stt", "tts"}
v_univ_rec: dict[str, int] = {r: 0 for r in v_roles}
for vm in voice_models:
    vid = vm.get("id", "")
    vrole = vm.get("role", "")
    vfile = vm.get("file", "")
    vbytes = vm.get("bytes", 0)
    vsha = vm.get("sha256", "")
    vmem = vm.get("memory_needed", 0)
    vplats = vm.get("platforms")
    vurl = vm.get("url")
    if not isinstance(vid, str) or not vid.strip() or vid.lower() in v_seen_ids:
        fail(f"voice model manifest: invalid or duplicate id {vid!r}")
    v_seen_ids.add(vid.lower())
    if vrole not in v_roles:
        fail(f"voice model manifest: unknown role {vrole!r} for {vid}")
    if not isinstance(vfile, str) or not vfile or vfile.lower() in v_seen_files:
        fail(f"voice model manifest: invalid or duplicate file {vfile!r} for {vid}")
    v_seen_files.add(vfile.lower())
    if not isinstance(vbytes, int) or vbytes <= 0:
        fail(f"voice model manifest: non-positive bytes for {vid}")
    if not isinstance(vmem, int) or vmem <= 0:
        fail(f"voice model manifest: non-positive memory_needed for {vid}")
    if not isinstance(vsha, str) or not re.fullmatch(r"[0-9a-f]{64}", vsha):
        fail(f"voice model manifest: invalid sha256 for {vid}")
    if vplats is not None:
        if not isinstance(vplats, list) or not vplats or any(p not in known_platforms for p in vplats):
            fail(f"voice model manifest: invalid platforms {vplats!r} for {vid}")
    if vurl is not None:
        if not isinstance(vurl, str) or not vurl.startswith("https://") or any(ch.isspace() for ch in vurl) or not vurl.endswith(f"/{vfile}"):
            fail(f"voice model manifest: invalid url {vurl!r} for {vid}")
    if vm.get("recommended") is True and vplats is None and vrole in v_univ_rec:
        v_univ_rec[vrole] += 1
if voice_models:
    for role, cnt in sorted(v_univ_rec.items()):
        if cnt != 1:
            fail(f"voice model manifest: expected 1 universal recommended model for role {role!r}, found {cnt}")

if "assets/lists/voice_models.json" not in ios_yml:
    fail("voice model manifest: apps/ios/project.yml must bundle assets/lists/voice_models.json")
if "assets/lists/voice_models.json" not in macos_yml:
    fail("voice model manifest: apps/macos/project.yml must bundle assets/lists/voice_models.json")

# Enforce runtime SOT: mobile model code must load bundled models.json instead of hardcoding GGUFs or SHA-256s.
for label in (
    "apps/ios/Core/Ask/AskModels.swift",
    "apps/android/app/src/main/java/org/homefellow/app/ask/AskModels.kt",
):
    src = read_text(label)
    hardcoded_ggufs = re.findall(r'"[^"\s]+\.gguf"', src)
    hardcoded_shas = re.findall(r'"[0-9a-f]{64}"', src)
    if hardcoded_ggufs:
        fail(f"ask model SOT: {label} must load assets/lists/models.json at runtime (found hardcoded GGUF: {hardcoded_ggufs})")
    if hardcoded_shas:
        fail(f"ask model SOT: {label} must load assets/lists/models.json at runtime (found hardcoded SHA-256)")

# ---------------------------------------------------------------------------
# 4. Public-repo leak guard
# ---------------------------------------------------------------------------
tracked_raw = subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
tracked_files = [p.decode("utf-8", errors="surrogateescape") for p in tracked_raw.split(b"\0") if p]

if re.search(r"mailbox-staging\.homefellow\.org", android_gradle):
    fail("public-repo leak guard: apps/android/app/build.gradle.kts must not contain mailbox-staging.homefellow.org")

# ---------------------------------------------------------------------------
# 5. Cloudflare deploy wrangler sanity (no test-hooks, privacy settings intact)
# ---------------------------------------------------------------------------
deploy_wranglers = (
    "services/mailbox/wrangler.toml",
    "services/mailbox/wrangler.staging.toml",
    "services/wake/wrangler.toml",
    "services/wake/wrangler.staging.toml",
)
for rel in deploy_wranglers:
    text = read_text(rel)
    non_comment_lines = [line.split("#", 1)[0] for line in text.splitlines()]
    active = "\n".join(non_comment_lines)
    if re.search(r"\btest-hooks\b", active):
        fail(f"wrangler sanity: {rel} must NOT enable test-hooks")
    if not re.search(r"^\s*workers_dev\s*=\s*false\s*$", active, re.MULTILINE):
        fail(f"wrangler sanity: {rel} must set workers_dev = false")
    if not re.search(r"^\s*preview_urls\s*=\s*false\s*$", active, re.MULTILINE):
        fail(f"wrangler sanity: {rel} must set preview_urls = false")

for rel in ("services/wake/wrangler.toml", "services/wake/wrangler.staging.toml"):
    text = read_text(rel)
    active = "\n".join(line.split("#", 1)[0] for line in text.splitlines())
    if not re.search(r"^\s*invocation_logs\s*=\s*false\s*$", active, re.MULTILINE):
        fail(f"wrangler sanity: {rel} must set invocation_logs = false (wake URLs must never be logged)")

# Verify native FFI release build scripts omit `file-keys` (the desktop/harness FileKeyStore + test hooks feature).
for rel in (
    "apps/ios/scripts/build-ffi.sh",
    "apps/macos/scripts/build-ffi.sh",
    "apps/android/scripts/build-core.sh",
):
    text = read_text(rel)
    active = "\n".join(line.split("#", 1)[0] for line in text.splitlines())
    if "--no-default-features" not in active:
        fail(f"ffi release guard: {rel} must build homefellow-ffi with --no-default-features")
    if re.search(r"\bfile-keys\b", active):
        fail(f"ffi release guard: {rel} must NOT enable the file-keys feature in native builds")
    if "open(folder" not in active and "open`(`folder`" not in active:
        fail(f"ffi release guard: {rel} must retain the post-bindgen guard rejecting open(folder)")

# ---------------------------------------------------------------------------
# 6. Cross-repo tool pin sync (worker-build, Android NDK, wrangler)
# ---------------------------------------------------------------------------
worker_deploy = read_text("scripts/lib/worker-deploy.sh")
m_wb = re.search(r'WORKER_BUILD_VERSION="([^"]+)"', worker_deploy)
wb_ver = m_wb.group(1) if m_wb else None
if not wb_ver:
    fail("tool pin sync: could not parse WORKER_BUILD_VERSION from scripts/lib/worker-deploy.sh")
else:
    nightly_yml = read_text(".github/workflows/nightly.yml")
    m_nightly_wb = re.search(r"worker-build\s+--version\s+([0-9.]+)", nightly_yml)
    if not m_nightly_wb or m_nightly_wb.group(1) != wb_ver:
        fail(f"tool pin sync: .github/workflows/nightly.yml worker-build is {m_nightly_wb.group(1) if m_nightly_wb else None!r}, expected {wb_ver!r}")
    for rel in deploy_wranglers:
        command = (f'command = "cargo install -q worker-build --version {wb_ver} --locked && '
                   'python3 -IB ../../scripts/build_paths.py worker"')
        if command not in {line.strip() for line in read_text(rel).splitlines()}:
            fail(f"worker build: {rel} must use the pinned compiler and check local paths")
    for rel in ("services/mailbox/Cargo.toml", "services/wake/Cargo.toml"):
        m_crate = re.search(r'^\s*worker\s*=\s*"=([^"]+)"\s*$', read_text(rel), re.MULTILINE)
        if not m_crate or m_crate.group(1) != wb_ver:
            fail(f"tool pin sync: {rel} worker crate is {m_crate.group(1) if m_crate else None!r}, expected {wb_ver!r}")

pin = re.search(r'^readonly WRANGLER_VERSION="([0-9.]+)"$', worker_deploy, re.M)
wrangler_ver = pin.group(1) if pin else None
if not wrangler_ver:
    fail("tool pin sync: could not parse wrangler version from scripts/lib/worker-deploy.sh")
else:
    nightly_yml = read_text(".github/workflows/nightly.yml")
    m_nightly_wrangler = re.search(r"wrangler@([0-9.]+)", nightly_yml)
    if not m_nightly_wrangler or m_nightly_wrangler.group(1) != wrangler_ver:
        fail(f"tool pin sync: .github/workflows/nightly.yml wrangler is {m_nightly_wrangler.group(1) if m_nightly_wrangler else None!r}, expected {wrangler_ver!r}")

# ---------------------------------------------------------------------------
# 7. Design tokens (assets/design/tokens.json is the single source of truth)
# ---------------------------------------------------------------------------
# design.py checks generated palettes. test_design.py also checks the platform adapters.
# Type, spacing, motion, and fixed controls retain independent platform checks.
try:
    tokens = json.loads(read_text("assets/design/tokens.json") or "{}")
except Exception as exc:
    tokens = {}
    fail(f"design tokens: failed to parse assets/design/tokens.json: {exc}")


def tok_colour(entry: dict) -> tuple[str, float, str, float]:
    return (
        entry["light"].lstrip("#").upper(),
        float(entry.get("lightOpacity", 1)),
        entry["dark"].lstrip("#").upper(),
        float(entry.get("darkOpacity", 1)),
    )


def compare(label: str, kind: str, found: dict, wanted: dict, names: list[str] | None = None) -> None:
    if not found:
        fail(f"design tokens: could not read any {kind} from {label}")
        return
    for name in names if names is not None else list(wanted):
        if name not in found:
            fail(f"design tokens: {label} has no {kind} '{name}'")
        elif found[name] != wanted[name]:
            fail(f"design tokens: {label} {kind} '{name}' is {found[name]}, tokens.json says {wanted[name]}")


def swift_switch(text: str, header: str) -> dict[str, str]:
    """`case .a, .b: value` pairs of the `switch self` under a property's header."""
    m = re.search(re.escape(header) + r"\s*\{\s*switch self \{(.*?)\n\s*\}", text, re.S)
    out: dict[str, str] = {}
    if m:
        for case in re.finditer(r'case ([.\w, ]+): "?([\w-]+)"?', m.group(1)):
            for name in case.group(1).split(","):
                out[name.strip().lstrip(".")] = case.group(2)
    return out


if tokens:
    want_colour = {name: tok_colour(entry) for name, entry in tokens["colour"].items()}
    want_person = {name: tok_colour(entry) for name, entry in tokens["person"].items()}
    want_type = {name: (t["face"], str(t["size"]), str(t["line"])) for name, t in tokens["type"].items()}

    if sorted(want_person) != sorted(re.findall(r'"(\w+)"', re.search(r"pub const COLOURS: &\[&str\] = &\[(.*?)\];", read_text("crates/core/src/schema.rs"), re.S).group(1))):
        fail("design tokens: tokens.json person colours are not the core's COLOURS (crates/core/src/schema.rs)")

    ios_type_text = read_text("apps/ios/Design/Typography.swift")
    ios_face = swift_switch(ios_type_text, "var face: String")
    ios_size = swift_switch(ios_type_text, "var size: CGFloat")
    ios_line = swift_switch(ios_type_text, "var lineHeight: CGFloat")
    ios_type = {n: (ios_face.get(n, "?"), ios_size.get(n, "?"), ios_line.get(n, "?")) for n in ios_size}
    compare("apps/ios/Design/Typography.swift", "type style", ios_type, want_type)

    singles = ("margin", "sheetCorner", "tapTarget")

    def check_space(label: str, found: dict[str, int]) -> None:
        if not found:
            fail(f"design tokens: could not read Space from {label}")
            return
        scale = sorted(v for k, v in found.items() if k not in singles)
        if scale != tokens["space"]:
            fail(f"design tokens: {label} space scale is {scale}, tokens.json says {tokens['space']}")
        for name in singles:
            if found.get(name) != tokens[name]:
                fail(f"design tokens: {label} Space.{name} is {found.get(name)}, tokens.json says {tokens[name]}")

    m_space = re.search(r"enum Space \{(.*?)\n\}", read_text("apps/ios/Design/Surfaces.swift"), re.S)
    check_space(
        "apps/ios/Design/Surfaces.swift",
        {m.group(1): int(m.group(2)) for m in re.finditer(r"static let (\w+): CGFloat = (\d+)", m_space.group(1))} if m_space else {},
    )

    # Motion: the moments both phones play, with the guide's timings (docs/app.md, "Motion").
    want_motion = tokens["motion"]

    def check_motion(label: str, found: dict) -> None:
        if not found:
            fail(f"design tokens: could not read Motion from {label}")
            return
        for name, value in want_motion.items():
            if name not in found:
                fail(f"design tokens: {label} has no Motion '{name}'")
            elif found[name] != value:
                fail(f"design tokens: {label} Motion '{name}' is {found[name]}, tokens.json says {value}")

    ios_motion_text = read_text("apps/ios/Design/Motion.swift")
    ios_motion: dict = {}
    m_curve = re.search(r"static func settle\(_ duration: Double\) -> Animation \{ \.timingCurve\(([0-9., ]+), duration: duration\) \}", ios_motion_text)
    if m_curve:
        ios_motion["settle"] = [float(x) for x in m_curve.group(1).split(",")]
    for name, pattern in (
        ("doneStrike", r"static let doneStrike = settle\(([0-9.]+)\)"),
        ("doneHold", r"static let doneHold = ([0-9.]+)"),
        ("doneClose", r"static let doneClose = settle\(([0-9.]+)\)"),
        ("addedFlash", r"static let addedFlashDuration = ([0-9.]+)"),
        ("rowRoom", r"static let rowRoom = settle\(([0-9.]+)\)"),
        ("reduced", r"static let reduced = Animation\.easeInOut\(duration: ([0-9.]+)\)"),
    ):
        m_val = re.search(pattern, ios_motion_text)
        if m_val:
            ios_motion[name] = float(m_val.group(1))
    check_motion("apps/ios/Design/Motion.swift", ios_motion)

    # Mac: the same colours, names, faces and space scale; its seven type styles have a desktop's sizes (macType).
    mac_type_text = read_text("apps/macos/Design/MacTypography.swift")
    mac_face = swift_switch(mac_type_text, "var face: String")
    mac_size = swift_switch(mac_type_text, "var size: CGFloat")
    mac_line = swift_switch(mac_type_text, "var lineHeight: CGFloat")
    compare(
        "apps/macos/Design/MacTypography.swift",
        "type style",
        {n: (mac_face.get(n, "?"), mac_size.get(n, "?"), mac_line.get(n, "?")) for n in mac_size},
        {name: (t["face"], str(t["size"]), str(t["line"])) for name, t in tokens["macType"].items()},
    )
    for name, t in tokens["macType"].items():
        if t["face"] != tokens["type"][name]["face"]:
            fail(f"design tokens: tokens.json macType '{name}' face differs from the iPhone's")
    m_mac_space = re.search(r"enum MacSpace \{(.*?)\n\}", mac_type_text, re.S)
    mac_space = {m.group(1): int(m.group(2)) for m in re.finditer(r"static let (\w+): CGFloat = (\d+)", m_mac_space.group(1))} if m_mac_space else {}
    if sorted(mac_space.values()) != tokens["space"]:
        fail(f"design tokens: apps/macos/Design/MacTypography.swift MacSpace is {sorted(mac_space.values())}, tokens.json says {tokens['space']}")

    # Android: the personal app's Palette and Look, and the Family Screen's Ink.
    android_src = "apps/android/app/src/main/java/org/homefellow/app/"
    design_kt = read_text(android_src + "design/AppDesign.kt")
    kt_faces = {("display", None): "Gloock-Regular", ("text", "Normal"): "Onest-Regular", ("text", "Medium"): "Onest-Medium",
                ("text", "SemiBold"): "Onest-SemiBold", ("text", "Bold"): "Onest-Bold"}
    kt_type = {
        m.group(1): (kt_faces.get((m.group(2), m.group(3)), "?"), m.group(4), m.group(5))
        for m in re.finditer(
            r"val (\w+): TextStyle\s+get\(\) = TextStyle\(fontFamily = Type\.(\w+)(?:, fontWeight = FontWeight\.(\w+))?, "
            r"fontSize = (\d+)\.sp, lineHeight = (\d+)\.sp",
            design_kt,
        )
    }
    compare("android design/AppDesign.kt Look", "type style", kt_type, want_type)
    m_kt_space = re.search(r"object Space \{(.*?)\n\}", design_kt, re.S)
    check_space(
        "android design/AppDesign.kt",
        {m.group(1): int(m.group(2)) for m in re.finditer(r"val (\w+): Dp = (\d+)\.dp", m_kt_space.group(1))} if m_kt_space else {},
    )

    motion_kt = read_text(android_src + "design/Motion.kt")
    kt_motion: dict = {}
    m_kt_curve = re.search(r"val settleEasing: Easing = CubicBezierEasing\(([0-9.f, ]+)\)", motion_kt)
    if m_kt_curve:
        kt_motion["settle"] = [float(x.strip().rstrip("f")) for x in m_kt_curve.group(1).split(",")]
    for name, const in (("doneStrike", "DONE_STRIKE"), ("doneHold", "DONE_HOLD"), ("doneClose", "DONE_CLOSE"),
                        ("addedFlash", "ADDED_FLASH"), ("rowRoom", "ROW"), ("reduced", "REDUCED")):
        m_ms = re.search(rf"const val {const} = ([0-9_]+)", motion_kt)
        if m_ms:
            kt_motion[name] = int(m_ms.group(1).replace("_", "")) / 1000
    check_motion("android design/Motion.kt", kt_motion)

    kt_person = {
        m.group(1).lower(): (m.group(2).upper(), 1.0, m.group(3).upper(), 1.0)
        for m in re.finditer(r"\b([A-Z]\w+)\(0xFF([0-9A-Fa-f]{6}), 0xFF([0-9A-Fa-f]{6})\)", read_text(android_src + "screen/PersonColour.kt"))
    }
    compare("android screen/PersonColour.kt", "person colour", kt_person, want_person)

    # A person's colour is typed once in each app: a second table is how the apps drifted apart before.
    person_hexes = re.compile("|".join(sorted({h for c in want_person.values() for h in (c[0], c[2])})), re.I)
    once = {"apps/apple/Sources/Values/DesignTokens.swift", android_src + "screen/PersonColour.kt"}
    for rel in tracked_files:
        if rel.startswith("apps/") and rel.endswith((".swift", ".kt")) and rel not in once and "/Generated/" not in rel:
            path = root / rel
            if path.is_file() and person_hexes.search(path.read_text(encoding="utf-8", errors="replace")):
                fail(f"design tokens: {rel} types a person colour itself; use the palette's (Palette.person / personColor)")

    # The waiting sun (docs/app.md, Surfaces): the main button while it waits is the same sun at waitingSun.sun with
    # its ink words at waitingSun.words, on every platform and in both looks (never an outline).
    want_wait = (float(tokens["waitingSun"]["sun"]), float(tokens["waitingSun"]["words"]))

    def check_waiting(label: str, sun: str | None, words: str | None) -> None:
        if sun is None or words is None:
            fail(f"design tokens: could not read the waiting sun's opacities from {label}")
            return
        got = (float(sun.rstrip("f")), float(words.rstrip("f")))
        if got != want_wait:
            fail(f"design tokens: {label} waiting sun is sun {got[0]} / words {got[1]}, tokens.json says sun {want_wait[0]} / words {want_wait[1]}")

    def swift_waiting(rel: str) -> None:
        text = read_text(rel)
        m_sun = re.search(r"static let waitingFill(?:: \w+)? = ([0-9.]+)", text)
        m_words = re.search(r"static let waitingWords(?:: \w+)? = ([0-9.]+)", text)
        check_waiting(rel, m_sun and m_sun.group(1), m_words and m_words.group(1))
        if re.search(r"waiting && \w+ == \.dark|outlined = waiting", text):
            fail(f"design tokens: {rel} draws the waiting sun as an outline in dark; tokens.json's waitingSun is the same in both looks")

    swift_waiting("apps/ios/Design/Surfaces.swift")
    swift_waiting("apps/macos/Design/MacTypography.swift")
    m_kt_sun = re.search(r"const val SUN_WAITING_ALPHA = ([0-9.]+f?)", design_kt)
    m_kt_words = re.search(r"const val (?:\w*WORDS\w*WAITING\w*|\w*WAITING\w*WORDS\w*) = ([0-9.]+f?)", design_kt)
    kt_words = m_kt_words.group(1) if m_kt_words else None
    if kt_words is None and m_kt_sun and re.search(r"graphicsLayer \{ alpha = if \(enabled\) 1f else SUN_WAITING_ALPHA \}", design_kt):
        kt_words = m_kt_sun.group(1)  # the whole button fades, its words with it
    check_waiting("android design/AppDesign.kt", m_kt_sun and m_kt_sun.group(1), kt_words)

    # A hairline is hairlineWidth.devicePixels thick (docs/app.md, Surfaces): read from each app's hairline view.
    if tokens["hairlineWidth"]["devicePixels"] != 1:
        fail("design tokens: tokens.json hairlineWidth.devicePixels is not 1; teach section 7 the new width")
    one_pixel = re.compile(
        r"Dp\.Hairline|\b1(?:\.0)?f?\s*/\s*(?:max\(\s*)?[\w.]*(?:[sS]cale|[dD]ensity|backingScaleFactor)|\b1(?:\.0)?f?\.toDp\(\)"
        r"|\b(?:onePixel|devicePixel|pixelWidth)\b"
    )

    def argument(text: str, start: int) -> str:
        """The expression from `start` to the comma or closing parenthesis that ends it."""
        depth, at = 0, start
        while at < len(text):
            ch = text[at]
            if ch in "([{":
                depth += 1
            elif ch in ")]}":
                if depth == 0:
                    break
                depth -= 1
            elif ch == "," and depth == 0:
                break
            at += 1
        return text[start:at].strip()

    for label, rel, body_re, arg_re in (
        ("apps/ios/Design/Surfaces.swift Hairline", "apps/ios/Design/Surfaces.swift", r"struct Hairline: View \{(.*?)\n\}", r"\.frame\(height:"),
        ("apps/macos/Design/MacTypography.swift MacHairline", "apps/macos/Design/MacTypography.swift", r"struct MacHairline: View \{(.*?)\n\}", r"\.frame\(height:"),
        ("android design/Rows.kt Hairline", android_src + "design/Rows.kt", r"fun Hairline\(modifier: Modifier = Modifier\) \{(.*?)\n\}", r"thickness ="),
    ):
        m_body = re.search(body_re, read_text(rel), re.S)
        m_arg = re.search(arg_re, m_body.group(1)) if m_body else None
        if not m_arg:
            fail(f"design tokens: could not read the hairline's thickness from {label}")
            continue
        width = argument(m_body.group(1), m_arg.end())
        if not one_pixel.search(width):
            fail(f"design tokens: {label} is {width!r} thick, tokens.json says one device pixel")

# ---------------------------------------------------------------------------
# Summary
# ---------------------------------------------------------------------------
if failures:
    print("FAIL: contract checks found issues:", file=sys.stderr)
    for item in failures:
        print(f"  - {item}", file=sys.stderr)
    sys.exit(1)

print(
    f"OK: contracts verified "
    f"(version={version_text}, iroh={pin_ver}, models={len(models)}, tracked={len(tracked_files)})"
)
PY
