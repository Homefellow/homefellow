#!/bin/sh
# Builds the native macOS app. Runs on a Mac with Xcode and xcodegen installed.
# Pass --debug-only to skip the Release leak-verification build.
# Everything it produces stays inside the repository:
#   target/app-macos/             Rust static library (no FileKeyStore)
#   apps/macos/Generated/         Swift bindings, XCFramework, Assets.xcassets, Info.plist
#   apps/macos/Homefellow.xcodeproj
#   apps/macos/build/             xcodebuild derived data; the app is at
#                                 apps/macos/build/Build/Products/Debug/Homefellow.app
set -eu
case "${HF_CHANNEL-production}" in
    production) ;;
    development|staging)
        [ "$#" -eq 0 ] || { echo "Use HF_CHANNEL alone to select the preview configuration" >&2; exit 64; }
        exec "$(dirname "$0")/../apple/build.sh" macos ;;
    *) echo "Unknown HF_CHANNEL" >&2; exit 64 ;;
esac
debug_only=0
if [ "${1:-}" = "--debug-only" ]; then
    debug_only=1
fi
cd "$(dirname "$0")"
app=$(pwd)
root=$(cd ../.. && pwd)
# Keep the hosted runner's rustup proxies available after the usual build tools.
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/app-macos}"
export MACOSX_DEPLOYMENT_TARGET=15.0
export CARGO_PROFILE_RELEASE_DEBUG=0
step() { printf '== %s\n' "$*"; }

sh "$app/scripts/build-ffi.sh"

step "xcode project"
xcodegen generate --quiet

step "app (Debug)"
xcodebuild -quiet \
    -project Homefellow.xcodeproj -scheme Homefellow -configuration Debug \
    -destination 'platform=macOS' \
    -derivedDataPath build build
bin=build/Build/Products/Debug/Homefellow.app

if find "$bin" -type f -exec grep -l "FileKeyStore" {} + 2>/dev/null | head -1 | grep -q .; then
    echo "the macOS app holds the file key store" >&2
    exit 1
fi
if ! find "$bin" -type f -exec grep -l "KeychainStore" {} + 2>/dev/null | head -1 | grep -q .; then
    echo "the macOS app lacks the Keychain store: the check is looking in the wrong place" >&2
    exit 1
fi
echo "checked: the file key store is not in the macOS app"

if [ "$debug_only" -eq 1 ]; then
    echo "built $app/$bin (debug only)"
    exit 0
fi

step "app (Release leak check)"
xcodebuild -quiet \
    -project Homefellow.xcodeproj -scheme Homefellow -configuration Release \
    -destination 'platform=macOS' \
    -derivedDataPath build build
release=build/Build/Products/Release/Homefellow.app
python3 "$root/scripts/build_paths.py" check "$release/Contents/MacOS/Homefellow"
if find "$release" -type f -exec grep -l "FileKeyStore" {} + 2>/dev/null | head -1 | grep -q .; then
    echo "the release macOS app holds the file key store" >&2
    exit 1
fi
for word in HFPreview HFDemoFamily HFPlace HFMacSnapshotDir HFDemoEvents HFSeedMailbox HFJoinInvite HFWriteInvite HFResetHousehold HFWindowRect HFMacStressLog; do
    if find "$release" -type f -exec grep -l "$word" {} + 2>/dev/null | head -1 | grep -q .; then
        echo "the release macOS build holds \"$word\"" >&2
        exit 1
    fi
done
echo "checked: release macOS build passes leak check"
echo "built $app/$bin"
