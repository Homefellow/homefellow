#!/usr/bin/env bash
# Pre-release verification gate before tagging or publishing a Homefellow release.
# Does NOT push, tag, or deploy anything.
#
#   scripts/release-preflight.sh --strict --evidence /absolute/path/to/qualification.json
#   scripts/release-preflight.sh [--allow-branch] [--allow-dirty] [--skip-tests] [--skip-signing-check]
#
# Besides the contracts and tests, it checks what every Apple build must carry (scripts/lib/release_capabilities.py):
# the iPhone's and the Mac's iCloud Documents (automatic backups), the iPhone's share extension, and the Mac's
# Sparkle updater with its public key. The signing profiles are read where they are kept: in
# ${HOMEFELLOW_CONFIG_DIR:-~/.config/homefellow} here, or, when HOMEFELLOW_IOS_HOST names the build Mac and they
# aren't here, in ${HOMEFELLOW_REMOTE_CONFIG_DIR:-.config/homefellow} on it (read only, over ssh).
set -euo pipefail

usage() {
    cat <<'EOF'
Usage: scripts/release-preflight.sh [advisory options]
       scripts/release-preflight.sh --strict --evidence /absolute/path/to/qualification.json

Strict mode checks reviewed packages, complete hosted results and device receipts
on clean main or a supported maintenance branch. See docs/qualification.md. It rejects all advisory overrides.

Advisory options:
  --allow-branch   Allow running from a branch other than `main`.
  --allow-dirty    Allow uncommitted changes (local testing only).
  --skip-tests     Skip `scripts/test.sh full` (still runs contract, and git/changelog checks).
  --skip-signing-check
                   Don't read the signing profiles (still checks the repository's wiring). Says loudly that the
                   iCloud Documents and share extension profiles were not checked.
  -h, --help       Show this help.
EOF
}

strict=0
evidence=""
allow_branch=0
allow_dirty=0
skip_tests=0
skip_signing=0

while [ "$#" -gt 0 ]; do
    case "$1" in
        --strict) strict=1; shift ;;
        --evidence)
            if [ "$#" -lt 2 ] || [ -n "$evidence" ] || [[ "$2" != /* ]]; then
                echo "--evidence requires one absolute index path" >&2
                exit 64
            fi
            evidence="$2"
            shift 2 ;;
        --allow-branch) allow_branch=1; shift ;;
        --allow-dirty) allow_dirty=1; shift ;;
        --skip-tests) skip_tests=1; shift ;;
        --skip-signing-check) skip_signing=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "unknown option: $1" >&2; usage >&2; exit 64 ;;
    esac
done

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

version="$(tr -d ' \r\n' < "$root/VERSION")"
branch="$(git rev-parse --abbrev-ref HEAD)"
rev="$(git rev-parse HEAD)"

index_digest() {
    python3 -IB -c 'import hashlib, sys
with open(sys.argv[1], "rb") as src:
    print(hashlib.file_digest(src, "sha256").hexdigest())' "$evidence"
}

if [ "$strict" -eq 1 ]; then
    if [ -z "$evidence" ] || (( allow_branch || allow_dirty || skip_tests || skip_signing )); then
        echo "Strict mode requires --evidence and forbids advisory overrides" >&2
        exit 64
    fi
    echo "==> Strict pre-tag preflight for v$version at $rev on $branch"
    python3 -IB "$root/scripts/lib/release_evidence.py" "$evidence"
    index_hash="$(index_digest)"
elif [ -n "$evidence" ]; then
    echo "--evidence requires --strict" >&2
    exit 64
else
    echo "==> Advisory preflight for v$version at $rev on $branch"
fi

if [ "$allow_branch" -eq 0 ]; then
    python3 -IB "$root/scripts/lib/release_evidence.py" --check-line
fi

if [ "$allow_dirty" -eq 0 ] && [ -n "$(git status --porcelain)" ]; then
    echo "FAIL: working tree is not clean (commit or stash changes, or pass --allow-dirty)" >&2
    exit 1
fi

if git rev-parse -q --verify "refs/tags/v${version}" >/dev/null 2>&1; then
    echo "NOTE: tag v${version} already exists locally (bump VERSION with scripts/bump-version.sh for a new release)"
fi

if [ -f "$root/CHANGELOG.md" ]; then
    if grep -Eq "^## \[?${version}\]?" "$root/CHANGELOG.md"; then
        echo "  OK CHANGELOG.md has an entry for ${version}"
    else
        echo "NOTE: CHANGELOG.md does not yet have a '## [${version}]' section (only [Unreleased])."
    fi
fi

echo "==> running contract, node installer, and appcast checks"
"$root/scripts/check-contracts.sh"
"$root/services/node/install-test.sh"
python3 "$root/scripts/generate-appcast.py" --self-test

echo "==> checking what every Apple build carries (iCloud Documents, share extension, Sparkle)"
python3 "$root/scripts/lib/release_capabilities.py" --self-test
# Report missing signing profiles even if the repository also needs its Sparkle key.
apple_failed=0
python3 "$root/scripts/lib/release_capabilities.py" wiring || apple_failed=1

if [ "$skip_signing" -eq 1 ]; then
    echo "WARNING: --skip-signing-check: the signing profiles were NOT checked for iCloud Documents, the app group"
    echo "         and the share extension; apps/ios/scripts/release-mac.sh and apps/macos/scripts/release-dmg.sh"
    echo "         still refuse to sign without them."
else
    profiles="$(mktemp -d)"
    trap 'rm -rf "$profiles"' EXIT
    config_dir="${HOMEFELLOW_CONFIG_DIR:-$HOME/.config/homefellow}"
    remote_dir="${HOMEFELLOW_REMOTE_CONFIG_DIR:-.config/homefellow}"
    for name in ios-homefellow.mobileprovision ios-homefellow-share.mobileprovision macos-homefellow.provisionprofile; do
        if [ -f "$config_dir/$name" ]; then
            cp "$config_dir/$name" "$profiles/$name"
        elif [ -n "${HOMEFELLOW_IOS_HOST:-}" ]; then
            printf '%s\n' "$remote_dir/$name" | grep -Eqx '[A-Za-z0-9._/~-]+' \
                || { echo "FAIL: HOMEFELLOW_REMOTE_CONFIG_DIR holds characters this script won't pass to ssh" >&2; exit 1; }
            ssh -o BatchMode=yes "$HOMEFELLOW_IOS_HOST" "test -f $remote_dir/$name && cat $remote_dir/$name" \
                > "$profiles/$name" 2>/dev/null || rm -f "$profiles/$name"
        fi
    done
    if ! python3 "$root/scripts/lib/release_capabilities.py" profiles \
        --ios-app "$profiles/ios-homefellow.mobileprovision" \
        --ios-share "$profiles/ios-homefellow-share.mobileprovision" \
        --mac-app "$profiles/macos-homefellow.provisionprofile"; then
        echo "FAIL: a release signed with these profiles would ship without automatic backups or Share → Homefellow" >&2
        echo "      (looked in $config_dir${HOMEFELLOW_IOS_HOST:+ and on the build Mac in ~/$remote_dir}; docs/releases.md)" >&2
        apple_failed=1
    fi
fi
if [ "$apple_failed" -ne 0 ]; then
    exit 1
fi

if [ "$strict" -eq 1 ]; then
    echo "==> running the complete local and browser tiers"
    "$root/scripts/test.sh" full --require-all
    "$root/scripts/test.sh" browser
    python3 -IB "$root/scripts/lib/release_evidence.py" "$evidence"
    [ "$rev" = "$(git rev-parse HEAD)" ] && [ "$index_hash" = "$(index_digest)" ] \
        || { echo "Source or evidence changed during preflight" >&2; exit 1; }
    echo "Strict pre-tag checks passed for v$version at $rev. Check existing authorization for the action and destination (AGENTS.md)."
else
    if [ "$skip_tests" -eq 0 ]; then
        echo "==> running full local verification suite (scripts/test.sh full)"
        "$root/scripts/test.sh" full
    else
        echo "WARNING: full local tests skipped."
    fi
    echo "Advisory checks finished for v$version at $rev. Release qualification remains separate."
fi
