#!/bin/sh
# Builds the iOS/iPadOS app for the simulator. Runs on a Mac (tools/harness/app.py build syncs and calls it).
# Pass --debug-only to skip the Release leak-verification build (used by fast debug/test runs).
# Everything it makes stays inside the repository:
#   target/app-ios/              Rust for aarch64-apple-ios-sim, built without the file key store
#   apps/ios/Generated/          Swift bindings, the XCFramework, the asset catalog, Info.plist
#   apps/ios/Homefellow.xcodeproj
#   apps/ios/build/              xcodebuild's derived data; the app is at
#                                apps/ios/build/Build/Products/Debug-iphonesimulator/Homefellow.app
set -eu
case "${HF_CHANNEL-production}" in
    production) ;;
    development|staging)
        [ "$#" -eq 0 ] || { echo "Use HF_CHANNEL alone to select the preview configuration" >&2; exit 64; }
        exec "$(dirname "$0")/../apple/build.sh" ios ;;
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
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/app-ios}"
export IPHONEOS_DEPLOYMENT_TARGET=18.0
export CARGO_PROFILE_RELEASE_DEBUG=0
step() { printf '== %s\n' "$*"; }

sh "$app/scripts/build-ffi.sh" aarch64-apple-ios-sim

step "xcode project"
xcodegen generate --quiet

step "app"
xcodebuild -quiet \
    -project Homefellow.xcodeproj -scheme Homefellow -configuration Debug \
    -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' \
    -derivedDataPath build build
bin=build/Build/Products/Debug-iphonesimulator/Homefellow.app
# The binary may be a stub with the code in a debug dylib beside it; look in every file of the app.
if find "$bin" -type f -exec grep -l "FileKeyStore" {} + 2>/dev/null | head -1 | grep -q .; then
    echo "the app holds the file key store" >&2
    exit 1
fi
if ! find "$bin" -type f -exec grep -l "KeychainStore" {} + 2>/dev/null | head -1 | grep -q .; then
    echo "the app lacks the Keychain store: the check is looking in the wrong place" >&2
    exit 1
fi
echo "checked: the file key store is not in the app"

if [ "$debug_only" -eq 1 ]; then
    echo "built $app/$bin (debug only)"
    exit 0
fi

step "a release build, which must hold none of the debug-only switches, the Riveras seed or the gallery"
xcodebuild -quiet \
    -project Homefellow.xcodeproj -scheme Homefellow -configuration Release \
    -sdk iphonesimulator -destination 'generic/platform=iOS Simulator' \
    -derivedDataPath build build
release=build/Build/Products/Release-iphonesimulator/Homefellow.app
python3 "$root/scripts/build_paths.py" check "$release/Homefellow"
for word in HFPreview HFDemoFamily HFSeedMailbox HFPlace HFDemoEvents HFJoinInvite HFWriteInvite HFResetHousehold "At the largest text size" "setting the Riveras up"; do
    if find "$release" -type f -exec grep -l "$word" {} + 2>/dev/null | head -1 | grep -q .; then
        echo "the release build holds \"$word\"" >&2; exit 1
    fi
    if ! find "$bin" -type f -exec grep -l "$word" {} + 2>/dev/null | head -1 | grep -q .; then
        echo "the debug build lacks \"$word\": the check is looking in the wrong place" >&2; exit 1
    fi
done
echo "checked: the release build holds no debug-only switches"
echo "built $app/$bin"
