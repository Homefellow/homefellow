#!/bin/sh
# Homefellow (apps/ios) for real phones. Runs from a Linux build host, copies the repository to a Mac over SSH,
# and invokes apps/ios/scripts/release-mac.sh there:
#   apps/ios/scripts/release.sh build [mailbox]     builds for phones (Release) and signs with the Ad Hoc profile
#                                                   for org.homefellow.app; the .ipa stays on the Mac
#   apps/ios/scripts/release.sh release [mailbox]   the same, then publishes to App Shelf
# Both commands require explicit production signing authority. For release, include delivery to App Shelf.
#
# What's baked into the build (Info.plist), from an argument or the environment:
#   HF_MAILBOX_ADDRESS, HF_WAKE_RELAY, HF_MODEL_BASE_URL, HF_BUILD_LABEL
#                                    baked into Info.plist (https only; HF_WAKE_RELAY optional)
# Every machine-specific value comes from the environment:
#   HOMEFELLOW_VOICE_LOCAL Build with the local speech runtime on the Mac (0 or 1)
#   HOMEFELLOW_IOS_HOST     SSH host for the build Mac (required)
#   HOMEFELLOW_IOS_DIR      the copy's folder on the Mac, under its home folder (default
#                           Development/homefellow-app-release, apart from simulator folders)
#   APP_SHELF_BASE_URL      App Shelf's address (release only; required)
#   HOMEFELLOW_CONFIG_DIR, HOMEFELLOW_SHARED_APPLE_CONFIG_DIR, IOS_BUILD_NUMBER,
#   IOS_APS_ENVIRONMENT, IOS_EXPORT_METHOD, IOS_SHARE_PROFILE, IOS_ALLOW_MISSING_CAPABILITIES: passed on to the Mac's step
#                           (apps/ios/scripts/release-mac.sh says what each is)
set -eu
cd "$(dirname "$0")/../../.."
host="${HOMEFELLOW_IOS_HOST:-}"
[ -n "$host" ] || { echo "set HOMEFELLOW_IOS_HOST to the SSH host of your build Mac" >&2; exit 64; }
dir=${HOMEFELLOW_IOS_DIR:-Development/homefellow-app-release}
what=${1:-}
mailbox=${2:-${HF_MAILBOX_ADDRESS:-}}
[ -n "$mailbox" ] || { echo "pass a mailbox URL or set HF_MAILBOX_ADDRESS (https://...)" >&2; exit 64; }
mailbox=${mailbox%/}
wake_relay=${HF_WAKE_RELAY:-}
wake_relay=${wake_relay%/}
model_base=${HF_MODEL_BASE_URL-https://releases.homefellow.org/models}
model_base=${model_base%/}
voice_local=${HOMEFELLOW_VOICE_LOCAL:-0}
case "$voice_local" in 0|1) ;; *) echo "HOMEFELLOW_VOICE_LOCAL must be 0 or 1" >&2; exit 64 ;; esac

case "$what" in
    build|release) ;;
    *) echo "usage: apps/ios/scripts/release.sh build|release [mailbox]" >&2; exit 64 ;;
esac
HF_BUILD_LABEL=${HF_BUILD_LABEL:-}
python3 -IB apps/apple/channel.py production "$mailbox"

# Only values made of these characters are passed through ssh, so nothing in them is read by the remote shell.
safe() { [ -z "$1" ] || printf '%s\n' "$1" | grep -Eqx '[A-Za-z0-9._:/~-]+'; }
for v in "$dir" "$mailbox" "$wake_relay" "$model_base" "$HF_BUILD_LABEL" "${APP_SHELF_BASE_URL:-}" "${HOMEFELLOW_CONFIG_DIR:-}" \
    "${HOMEFELLOW_SHARED_APPLE_CONFIG_DIR:-}" "${IOS_BUILD_NUMBER:-}" \
    "${IOS_APS_ENVIRONMENT:-}" "${IOS_EXPORT_METHOD:-}" "${IOS_SHARE_PROFILE:-}" "${IOS_ALLOW_MISSING_CAPABILITIES:-}"; do
    safe "$v" || { echo "a value holds characters this script won't pass to the Mac" >&2; exit 64; }
done
# A release build takes https mailboxes only; the Mac's step checks the addresses' shape too.
case "$mailbox" in https://?*) ;; *) echo "the mailbox must be an https address" >&2; exit 64 ;; esac
case "$wake_relay" in ''|https://?*) ;; *) echo "HF_WAKE_RELAY must be an https address" >&2; exit 64 ;; esac
case "$model_base" in ''|https://?*) ;; *) echo "HF_MODEL_BASE_URL must be an https address" >&2; exit 64 ;; esac

if [ "$what" = release ]; then
    [ -n "${APP_SHELF_BASE_URL:-}" ] || { echo "set APP_SHELF_BASE_URL to App Shelf's address" >&2; exit 64; }
fi
# A build names the commit it came from, so what's built must be exactly that commit: everything the app is made
# of, committed, and nothing untracked beside it.
if [ -n "$(git status --porcelain -- apps/ios apps/apple scripts/build_paths.py rust-toolchain.toml assets crates vendor Cargo.toml Cargo.lock VERSION tools/harness/apple-sync.exclude tools/harness/apple_sync.py)" ]; then
    echo "commit the app first: a build names its commit" >&2
    exit 1
fi
revision=$(git rev-parse HEAD)

# Use the same source mirror as the simulator and device harnesses.
python3 -IB tools/harness/apple_sync.py "$host" "$dir"

ssh "$host" "HF_MAILBOX_ADDRESS='$mailbox' HF_WAKE_RELAY='$wake_relay' HF_MODEL_BASE_URL='$model_base' HF_BUILD_LABEL='$HF_BUILD_LABEL' \
    HOMEFELLOW_VOICE_LOCAL='$voice_local' \
    APP_SOURCE_REVISION='$revision' APP_SHELF_BASE_URL='${APP_SHELF_BASE_URL:-}' \
    HOMEFELLOW_CONFIG_DIR='${HOMEFELLOW_CONFIG_DIR:-}' \
    HOMEFELLOW_SHARED_APPLE_CONFIG_DIR='${HOMEFELLOW_SHARED_APPLE_CONFIG_DIR:-}' \
    IOS_BUILD_NUMBER='${IOS_BUILD_NUMBER:-}' \
    IOS_APS_ENVIRONMENT='${IOS_APS_ENVIRONMENT:-}' \
    IOS_EXPORT_METHOD='${IOS_EXPORT_METHOD:-}' \
    IOS_SHARE_PROFILE='${IOS_SHARE_PROFILE:-}' \
    IOS_ALLOW_MISSING_CAPABILITIES='${IOS_ALLOW_MISSING_CAPABILITIES:-}' \
    bash $dir/apps/ios/scripts/release-mac.sh $what"
