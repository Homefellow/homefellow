#!/usr/bin/env bash
# Updates the synchronized Homefellow version across VERSION, Cargo manifests, Apple and Android apps and the Home Assistant add-on,
# then runs scripts/check-contracts.sh to verify consistency.
#
#   scripts/bump-version.sh <X.Y.Z>
#   scripts/bump-version.sh --dry-run <X.Y.Z>
set -euo pipefail

usage() {
    cat <<'EOF'
Usage: scripts/bump-version.sh [--dry-run] [--no-locks] <X.Y.Z>

Updates:
  - VERSION
  - Cargo.toml ([workspace.package].version)
  - services/mailbox/Cargo.toml ([package].version)
  - apps/web/Cargo.toml ([package].version)
  - services/wake/Cargo.toml ([package].version)
  - services/relay/check/Cargo.toml ([package].version)
  - apps/ios/project.yml (MARKETING_VERSION)
  - apps/macos/project.yml (MARKETING_VERSION)
  - apps/android/app/build.gradle.kts (defaultVersionName)
  - services/node/home-assistant-addon/config.yaml (version)

Refreshes all 5 Cargo.lock files offline (unless --no-locks is passed) and runs
scripts/check-contracts.sh to confirm every version matches.
EOF
}

dry_run=0
update_locks=1
new_version=""
while [ "$#" -gt 0 ]; do
    case "$1" in
        --dry-run)
            dry_run=1
            shift
            ;;
        --no-locks)
            update_locks=0
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        -*)
            echo "unknown option: $1" >&2
            usage >&2
            exit 64
            ;;
        *)
            if [ -n "$new_version" ]; then
                echo "expected a single version argument" >&2
                usage >&2
                exit 64
            fi
            new_version="$1"
            shift
            ;;
    esac
done

if [ -z "$new_version" ]; then
    usage >&2
    exit 64
fi

if ! printf '%s\n' "$new_version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$'; then
    echo "version must be strict SemVer X.Y.Z (for iOS MARKETING_VERSION & Android versionName compatibility), got: $new_version" >&2
    exit 64
fi

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

python3 -I - "$new_version" "$dry_run" <<'PY'
import pathlib
import re
import sys

new_ver = sys.argv[1]
dry_run = sys.argv[2] == "1"
root = pathlib.Path.cwd()


def replace_toml_section_version(rel: str, section: str) -> None:
    path = root / rel
    lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
    in_section = False
    replaced = False
    out: list[str] = []
    for line in lines:
        stripped = line.split("#", 1)[0].strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            in_section = stripped == f"[{section}]"
        elif in_section and not replaced:
            m = re.match(r'^(\s*version\s*=\s*")([^"]+)(".*)$', line, re.DOTALL)
            if m:
                line = f"{m.group(1)}{new_ver}{m.group(3)}"
                replaced = True
        out.append(line)
    if not replaced:
        sys.exit(f"failed to update [{section}].version in {rel}")
    if dry_run:
        print(f"[dry-run] would update {rel} ([{section}].version -> {new_ver})")
    else:
        path.write_text("".join(out), encoding="utf-8")
        print(f"updated {rel} -> {new_ver}")


def replace_regex_all(rel: str, pattern: str, replacement: str, label: str, expected: int) -> None:
    path = root / rel
    text = path.read_text(encoding="utf-8")
    updated, count = re.subn(pattern, replacement, text, flags=re.MULTILINE)
    if count != expected:
        sys.exit(f"failed to update {label} in {rel} (matched {count} times, expected {expected})")
    if dry_run:
        print(f"[dry-run] would update {rel} ({label} x{count} -> {new_ver})")
    else:
        path.write_text(updated, encoding="utf-8")
        print(f"updated {rel} ({count}x) -> {new_ver}")


if dry_run:
    print(f"[dry-run] would update VERSION -> {new_ver}")
else:
    (root / "VERSION").write_text(f"{new_ver}\n", encoding="utf-8")
    print(f"updated VERSION -> {new_ver}")

replace_toml_section_version("Cargo.toml", "workspace.package")
replace_toml_section_version("services/mailbox/Cargo.toml", "package")
replace_toml_section_version("apps/web/Cargo.toml", "package")
replace_toml_section_version("services/wake/Cargo.toml", "package")
replace_toml_section_version("services/relay/check/Cargo.toml", "package")
replace_regex_all(
    "apps/ios/project.yml",
    r'^(\s*MARKETING_VERSION:\s*")([^"]+)(")$',
    rf'\g<1>{new_ver}\g<3>',
    "MARKETING_VERSION",
    expected=2,
)
replace_regex_all(
    "apps/macos/project.yml",
    r'^(\s*MARKETING_VERSION:\s*")([^"]+)(")$',
    rf'\g<1>{new_ver}\g<3>',
    "MARKETING_VERSION",
    expected=1,
)
replace_regex_all(
    "apps/android/app/build.gradle.kts",
    r'^(\s*val\s+defaultVersionName\s*=\s*")([^"]+)(")$',
    rf'\g<1>{new_ver}\g<3>',
    "defaultVersionName",
    expected=1,
)
replace_regex_all(
    "services/node/home-assistant-addon/config.yaml",
    r'^(version:\s*")([^"]+)(")$',
    rf'\g<1>{new_ver}\g<3>',
    "version",
    expected=1,
)
PY

if [ "$dry_run" -eq 1 ]; then
    echo "[dry-run] would refresh Cargo.lock across root, apps/web, services/mailbox, services/wake, services/relay/check"
    echo "[dry-run] skipping scripts/check-contracts.sh (no files modified)"
    exit 0
fi

export PATH="$HOME/.cargo/bin:$PATH"
if [ "$update_locks" -eq 1 ] && command -v cargo >/dev/null 2>&1; then
    echo "==> refreshing all 5 Cargo.lock files (offline, workspace versions only)"
    cargo update --workspace --offline
    cargo update --workspace --offline --manifest-path services/mailbox/Cargo.toml
    cargo update --workspace --offline --manifest-path apps/web/Cargo.toml
    cargo update --workspace --offline --manifest-path services/wake/Cargo.toml
    cargo update --workspace --offline --manifest-path services/relay/check/Cargo.toml
fi

echo "==> verifying contracts"
"$root/scripts/check-contracts.sh"
echo "Done. Review git diff, update CHANGELOG.md, and commit the version bump."
