#!/bin/bash
# The build Mac's half of tools/harness/device.py: test builds for real devices under the dev identifiers
# (org.homefellow.app.dev), from the copy device.py syncs to the Mac. Everything stays inside that copy:
#   target/apple/     Rust for the phone and the Mac (one folder, so the host's build scripts are shared)
#   build/ios, build/mac   xcodebuild's derived data
#   device-out/       the Mac app's zip
#
#   mac-build.sh ios <device udid> <team>   Release for that device, signed automatically by the team (run it
#                                           through gui-run.sh: signing needs the login Keychain). The device is
#                                           the destination, which registers it with the team, when it's unlocked;
#                                           locked, it's built for any iOS device and must be registered already.
#   mac-build.sh mac                        Release for Apple silicon Macs, signed ad hoc (no Hardened Runtime),
#                                           zipped
#   mac-build.sh prune                      removes the Rust and Xcode caches (the next build starts cold)
#
# From the environment: HF_MAILBOX_ADDRESS (required, https), HF_BUILD_LABEL, HF_MODEL_BASE_URL (when set),
# HF_DEVICE_BUILD_NUMBER, HF_WAKE_RELAY (optional, iOS only: the wake relay, https; the app is then signed with
# development push, HomefellowDevPush.entitlements). It stops, and says so, rather than leave the Mac with less than
# 10 GB free.
set -euo pipefail
what="${1:-}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$root"
export PATH="/usr/bin:/bin:/usr/sbin:/sbin:$HOME/.cargo/bin:/opt/homebrew/bin"
export CARGO_TARGET_DIR="$root/target/apple"
export CARGO_PROFILE_RELEASE_DEBUG=0
export IPHONEOS_DEPLOYMENT_TARGET=18.0
export MACOSX_DEPLOYMENT_TARGET=15.0
step() { printf '== %s\n' "$*"; }

readonly FLOOR_KB=$((10 * 1024 * 1024))
free_kb() { df -k "$HOME" | awk 'NR == 2 {print $4}'; }
kill_tree() {
    local p
    for p in $(pgrep -P "$1" 2>/dev/null); do kill_tree "$p"; done
    kill -TERM "$1" 2>/dev/null || true
}
# Runs a step, watching the disk: below the floor (with a little room), the step and everything it started stop.
guarded() {
    "$@" &
    local pid=$!
    while kill -0 "$pid" 2>/dev/null; do
        if (( $(free_kb) < FLOOR_KB + 300 * 1024 )); then
            echo "the Mac is down to $(( $(free_kb) / 1024 / 1024 )) GB free: stopping (python3 tools/harness/device.py prune frees this build's caches)" >&2
            kill_tree "$pid"
            wait "$pid" 2>/dev/null || true
            exit 75
        fi
        sleep 3
    done
    wait "$pid"
}
# A cold build needs about 3 GB more than a warm one: refuse before starting rather than stop halfway.
room_for() {
    local need_gb=1
    [[ -d "$CARGO_TARGET_DIR/$1" ]] || need_gb=4
    if (( $(free_kb) - need_gb * 1024 * 1024 < FLOOR_KB )); then
        echo "the Mac has $(( $(free_kb) / 1024 / 1024 )) GB free; this build needs about $need_gb GB and must leave 10 GB" >&2
        exit 75
    fi
}
plist() {
    local f="$1/Info.plist"
    [[ -f "$f" ]] || f="$1/Contents/Info.plist"
    /usr/libexec/PlistBuddy -c "Print :$2" "$f" 2>/dev/null || true
}
holds() { find "$1" -type f -exec grep -l "$2" {} + 2>/dev/null | head -1 | grep -q .; }

if [[ "$what" == prune ]]; then
    rm -rf "$root/target/apple" "$root/build"
    echo "removed the Rust and Xcode caches; $(( $(free_kb) / 1024 / 1024 )) GB free"
    exit 0
fi

mailbox="${HF_MAILBOX_ADDRESS:-}"
mailbox="${mailbox%/}"
[[ "$mailbox" =~ ^https://[A-Za-z0-9.-]+(:[0-9]+)?$ ]] || { echo 'HF_MAILBOX_ADDRESS must be an https address' >&2; exit 64; }
label="${HF_BUILD_LABEL:-}"
[[ "$label" =~ ^[a-z0-9-]{0,20}$ ]] || { echo 'HF_BUILD_LABEL must be a short lowercase word' >&2; exit 64; }
build_number="${HF_DEVICE_BUILD_NUMBER:-$(date -u +%Y%m%d%H%M)}"
[[ "$build_number" =~ ^[0-9]{1,18}$ ]] || { echo 'HF_DEVICE_BUILD_NUMBER must be digits' >&2; exit 64; }
relay="${HF_WAKE_RELAY:-}"
relay="${relay%/}"
[[ -z "$relay" || "$relay" =~ ^https://[A-Za-z0-9.-]+(:[0-9]+)?$ ]] || { echo 'HF_WAKE_RELAY must be an https address' >&2; exit 64; }
settings=(CURRENT_PROJECT_VERSION="$build_number" HF_MAILBOX_ADDRESS="$mailbox" HF_BUILD_LABEL="$label"
    COMPILER_INDEX_STORE_ENABLE=NO)
if [[ -n "${HF_MODEL_BASE_URL+set}" ]]; then settings+=(HF_MODEL_BASE_URL="$HF_MODEL_BASE_URL"); fi

case "$what" in
ios)
    udid="${2:-}"
    team="${3:-}"
    [[ "$udid" =~ ^[A-Fa-f0-9-]{20,}$ ]] || { echo 'usage: mac-build.sh ios <device udid> <team>' >&2; exit 64; }
    [[ "$team" =~ ^[A-Z0-9]{10}$ ]] || { echo 'usage: mac-build.sh ios <device udid> <team>' >&2; exit 64; }
    # Xcode can only take a device as the destination while it's unlocked (its developer disk image mounts).
    destination="id=$udid"
    if ! xcrun devicectl device info ddiServices --device "$udid" >/dev/null 2>&1; then
        echo "the device is locked (or its developer disk image won't mount): building for any iOS device" >&2
        destination="generic/platform=iOS"
    fi
    # Waking (HF_WAKE_RELAY): development push in the signature, and the build says so (HFPushEnvironment), so the
    # app registers its sandbox token as one. Both come from ios-dev-push.xcconfig: an -xcconfig file outranks the
    # command line.
    settings+=(HF_WAKE_RELAY="$relay")
    xcconfig="$root/tools/harness/device/ios-dev.xcconfig"
    if [[ -n "$relay" ]]; then xcconfig="$root/tools/harness/device/ios-dev-push.xcconfig"; fi
    room_for aarch64-apple-ios
    guarded sh apps/ios/scripts/build-ffi.sh aarch64-apple-ios
    step "xcode project"
    rm -rf "$root/build/ios/Build/Products/Release-iphoneos/Homefellow.app"
    python3 -IB apps/apple/channel.py device-project ios
    step "app $build_number, Release, for the device, signed by the team as org.homefellow.app.dev"
    guarded xcodebuild -quiet \
        -project apps/ios/Homefellow.xcodeproj -scheme Homefellow -configuration Release \
        -destination "$destination" -derivedDataPath "$root/build/ios" \
        -xcconfig "$xcconfig" \
        -allowProvisioningUpdates -allowProvisioningDeviceRegistration \
        DEVELOPMENT_TEAM="$team" "${settings[@]}" build
    app="$root/build/ios/Build/Products/Release-iphoneos/Homefellow.app"
    [[ "$(plist "$app" CFBundleIdentifier)" == org.homefellow.app.dev ]] || { echo 'the app is not org.homefellow.app.dev' >&2; exit 1; }
    [[ ! -e "$app/PlugIns" ]] || { echo 'the build holds a plug-in (the share extension), which needs an app group' >&2; exit 1; }
    [[ "$(plist "$app" HFMailboxAddress)" == "$mailbox" ]] || { echo 'the mailbox was not baked in' >&2; exit 1; }
    [[ "$(plist "$app" HFBuildLabel)" == "$label" ]] || { echo 'the build label was not baked in' >&2; exit 1; }
    [[ "$(plist "$app" HFWakeRelay)" == "$relay" ]] || { echo 'the wake relay was not baked in' >&2; exit 1; }
    if [[ -n "$relay" ]]; then
        [[ "$(plist "$app" HFPushEnvironment)" == development ]] || { echo 'the push environment was not baked in' >&2; exit 1; }
    fi
    for word in FileKeyStore HFPreview HFSeedMailbox HFPlace; do
        if holds "$app" "$word"; then echo "the build holds \"$word\"" >&2; exit 1; fi
    done
    holds "$app" KeychainStore || { echo 'the build lacks the Keychain store' >&2; exit 1; }
    # What the signature claims: the dev id and the team's own Keychain group, nothing else of Homefellow's, and
    # development push only when the build was asked to wake.
    codesign -d --entitlements :- "$app" > "$root/build/ios/signed.plist" 2>/dev/null
    ent() { /usr/libexec/PlistBuddy -c "Print :$1" "$root/build/ios/signed.plist" 2>/dev/null || true; }
    [[ "$(ent application-identifier)" == *.org.homefellow.app.dev ]] || { echo 'the app is signed for another id' >&2; exit 1; }
    [[ "$(ent keychain-access-groups:0)" == "$(ent application-identifier)" &&
       "$(plist "$app" HFKeychainAccessGroup)" == "$(ent application-identifier)" ]] || {
        echo "wrong development Keychain group" >&2; exit 1
    }
    if grep -Eq 'icloud|ubiquity|associated-domains|application-groups' "$root/build/ios/signed.plist"; then
        echo 'the app is signed with a capability this build must not claim' >&2; exit 1
    fi
    if [[ -n "$relay" ]]; then
        [[ "$(ent aps-environment)" == development ]] || { echo "the app isn't signed with development push: is Push Notifications on the team's org.homefellow.app.dev App ID?" >&2; exit 1; }
    elif grep -q aps-environment "$root/build/ios/signed.plist"; then
        echo 'the app is signed with push, which only a build with HF_WAKE_RELAY claims' >&2; exit 1
    fi
    if [[ -f "$app/embedded.mobileprovision" ]]; then
        security cms -D -i "$app/embedded.mobileprovision" > "$root/build/ios/profile.plist" 2>/dev/null
        if ! grep -qi "<string>$udid</string>" "$root/build/ios/profile.plist"; then
            echo "the team's profile doesn't list this device yet: unlock it, keep it unlocked, and build again (that registers it)" >&2
            exit 1
        fi
        expires="$(/usr/libexec/PlistBuddy -c 'Print :ExpirationDate' "$root/build/ios/profile.plist" 2>/dev/null || true)"
        echo "the profile lists this device; it expires $expires (the app stops opening then)"
    fi
    waking="no waking"
    if [[ -n "$relay" ]]; then waking="woken through $relay"; fi
    echo "built and checked $app (build $build_number${label:+, $label}, mailbox $mailbox, $waking)"
    ;;
mac)
    room_for aarch64-apple-darwin
    guarded sh apps/macos/scripts/build-ffi.sh aarch64-apple-darwin
    step "xcode project"
    python3 -IB apps/apple/channel.py device-project macos
    step "app $build_number, Release, Apple silicon, signed ad hoc as org.homefellow.app.dev"
    # No updater is linked by the preview project.
    guarded xcodebuild -quiet \
        -project apps/macos/Homefellow.xcodeproj -scheme Homefellow -configuration Release \
        -destination 'platform=macOS,arch=arm64' -derivedDataPath "$root/build/mac" \
        ARCHS=arm64 ONLY_ACTIVE_ARCH=NO \
        PRODUCT_BUNDLE_IDENTIFIER=org.homefellow.app.dev \
        CODE_SIGN_ENTITLEMENTS="$root/tools/harness/device/HomefellowMacDev.entitlements" \
        CODE_SIGN_STYLE=Manual CODE_SIGN_IDENTITY=- DEVELOPMENT_TEAM= ENABLE_HARDENED_RUNTIME=NO \
        CODE_SIGN_INJECT_BASE_ENTITLEMENTS=NO \
        HF_SPARKLE_PUBLIC_KEY= HF_WAKE_RELAY= "${settings[@]}" build
    app="$root/build/mac/Build/Products/Release/Homefellow Dev.app"
    [[ "$(plist "$app" CFBundleIdentifier)" == org.homefellow.app.dev ]] || { echo 'the app is not org.homefellow.app.dev' >&2; exit 1; }
    [[ "$(plist "$app" HFMailboxAddress)" == "$mailbox" ]] || { echo 'the mailbox was not baked in' >&2; exit 1; }
    [[ "$(plist "$app" HFBuildLabel)" == "$label" ]] || { echo 'the build label was not baked in' >&2; exit 1; }
    for word in FileKeyStore HFPreview HFMacSnapshotDir HFMacStressLog; do
        if holds "$app" "$word"; then echo "the build holds \"$word\"" >&2; exit 1; fi
    done
    holds "$app" KeychainStore || { echo 'the build lacks the Keychain store' >&2; exit 1; }
    codesign --verify --deep --strict "$app"
    [[ ! -e "$app/Contents/Frameworks/Sparkle.framework" ]] || { echo "unexpected updater" >&2; exit 1; }
    if codesign -d --entitlements :- "$app" 2>/dev/null | grep -Eq 'icloud|ubiquity|associated-domains|application-identifier'; then
        echo 'the signature carries an entitlement that needs a profile' >&2; exit 1
    fi
    mkdir -p "$root/device-out"
    rm -f "$root/device-out/Homefellow-mac.zip"
    ditto -c -k --sequesterRsrc --keepParent "$app" "$root/device-out/Homefellow-mac.zip"
    echo "built and checked $app (build $build_number${label:+, $label}, mailbox $mailbox)"
    echo "zipped $root/device-out/Homefellow-mac.zip"
    ;;
*)
    echo 'usage: mac-build.sh ios <device udid> <team> | mac | prune' >&2
    exit 64
    ;;
esac
