#!/usr/bin/env bash
# Build, sign (Developer ID + Hardened Runtime), package (.dmg), notarize, and staple
# Homefellow for macOS direct distribution (direct download package names).
# Does NOT upload or deploy anything; writes artifacts to apps/macos/out/release/<version>/.
#
# Usage:
#   apps/macos/scripts/release-dmg.sh [--arch aarch64|x86_64] [--no-notarize] [--dry-run]
#
# Environment variables:
#   HF_MAILBOX_ADDRESS      Required https:// mailbox URL (e.g. https://mailbox.homefellow.org)
#   HF_WAKE_RELAY           Optional https:// wake relay URL (e.g. https://wake.homefellow.org)
#   HF_MODEL_BASE_URL       Optional https:// Ask model CDN URL (default https://releases.homefellow.org/models)
#   HF_BUILD_LABEL          Optional short lowercase label (empty for production releases)
#   MACOS_BUILD_NUMBER      Optional monotonic build number (default UTC YYYYMMDDHHMM)
#   MACOS_SIGN_IDENTITY     Developer ID Application identity (required unless --dry-run)
#   NOTARY_KEYCHAIN_PROFILE Keychain profile created via `xcrun notarytool store-credentials`
#     OR App Store Connect API key env vars: ASC_KEY_ID, ASC_ISSUER_ID, ASC_PRIVATE_KEY_PATH
#   MACOS_PROVISION_PROFILE Developer ID provisioning profile for org.homefellow.app with iCloud Documents
#                           (iCloud.org.homefellow.app), embedded so automatic backups reach iCloud Drive
#                           (default ${HOMEFELLOW_CONFIG_DIR:-~/.config/homefellow}/macos-homefellow.provisionprofile)
#   MACOS_ALLOW_NO_ICLOUD   1 only for a local test build: sign without the profile (no automatic backups), loudly
#   HF_SPARKLE_FEED_URL     Optional override of the appcast address (Config/Homefellow.xcconfig)
#   HF_SPARKLE_PUBLIC_KEY   Optional override of Sparkle's EdDSA public key (Config/Homefellow.xcconfig); a release
#                           without one is refused, since the app would never accept an update
set -euo pipefail

APP_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ROOT="$(cd "$APP_DIR/../.." && pwd)"
VERSION="$(tr -d ' \r\n' < "$ROOT/VERSION")"
ARCH="aarch64"
NO_NOTARIZE=0
DRY_RUN=0

usage() {
    cat <<'EOF'
Usage: apps/macos/scripts/release-dmg.sh [options]

Options:
  --arch <a|x>     Target architecture: aarch64 (default) or x86_64
  --no-notarize    Skip xcrun notarytool submit & stapler (local verification only)
  --dry-run        Print planned build, signing, DMG, and notarization steps
  -h, --help       Show this help
EOF
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --arch) ARCH="${2:?--arch needs aarch64 or x86_64}"; shift 2 ;;
        --no-notarize) NO_NOTARIZE=1; shift ;;
        --dry-run) DRY_RUN=1; shift ;;
        -h|--help) usage; exit 0 ;;
        *) echo "release-dmg.sh: unknown option '$1'" >&2; usage >&2; exit 2 ;;
    esac
done

case "$ARCH" in
    aarch64|arm64) ARCH="aarch64"; RUST_TARGET="aarch64-apple-darwin"; XCODE_ARCH="arm64" ;;
    x86_64)        ARCH="x86_64";  RUST_TARGET="x86_64-apple-darwin";  XCODE_ARCH="x86_64" ;;
    *) echo "release-dmg.sh: unsupported --arch '$ARCH' (expected aarch64 or x86_64)" >&2; exit 2 ;;
esac

MAILBOX="${HF_MAILBOX_ADDRESS:-https://mailbox.homefellow.org}"
WAKE_RELAY="${HF_WAKE_RELAY:-}"
MODEL_BASE="${HF_MODEL_BASE_URL:-https://releases.homefellow.org/models}"
BUILD_LABEL="${HF_BUILD_LABEL:-}"
python3 -IB "$ROOT/apps/apple/channel.py" production "$MAILBOX"
BUILD_NUMBER="${MACOS_BUILD_NUMBER:-$(date -u +%Y%m%d%H%M)}"

readonly HTTPS_ADDRESS='^https://[A-Za-z0-9.-]+(:[0-9]+)?(/[A-Za-z0-9._~/-]*)?$'
[[ "$MAILBOX" =~ $HTTPS_ADDRESS ]] || { echo "HF_MAILBOX_ADDRESS must be an https:// URL" >&2; exit 64; }
[[ -z "$WAKE_RELAY" || "$WAKE_RELAY" =~ $HTTPS_ADDRESS ]] || { echo "HF_WAKE_RELAY must be an https:// URL" >&2; exit 64; }
[[ -z "$MODEL_BASE" || "$MODEL_BASE" =~ $HTTPS_ADDRESS ]] || { echo "HF_MODEL_BASE_URL must be an https:// URL" >&2; exit 64; }
[[ "$BUILD_NUMBER" =~ ^[0-9]{1,18}$ ]] || { echo "MACOS_BUILD_NUMBER must be 1..18 digits" >&2; exit 64; }

OUT_DIR="$APP_DIR/out/release/$VERSION"
DMG_NAME="Homefellow-${VERSION}-${ARCH}.dmg"
DMG_PATH="$OUT_DIR/$DMG_NAME"
ENTITLEMENTS="$APP_DIR/Config/HomefellowMac.entitlements"
readonly APP_ID="org.homefellow.app"
readonly ICLOUD_CONTAINER="iCloud.org.homefellow.app"
# Web invite links (https://homefellow.org/join#…) open the app when the profile allows the associated domain and
# homefellow.org serves its apple-app-site-associations file.
readonly APP_LINKS="applinks:homefellow.org"
PROFILE="${MACOS_PROVISION_PROFILE:-${HOMEFELLOW_CONFIG_DIR:-$HOME/.config/homefellow}/macos-homefellow.provisionprofile}"
ALLOW_NO_ICLOUD="${MACOS_ALLOW_NO_ICLOUD:-}"
[[ -z "$ALLOW_NO_ICLOUD" || "$ALLOW_NO_ICLOUD" == 1 ]] || { echo "MACOS_ALLOW_NO_ICLOUD must be empty or 1" >&2; exit 64; }
SPARKLE_SETTINGS=()
if [[ -n "${HF_SPARKLE_FEED_URL:-}" ]]; then SPARKLE_SETTINGS+=("HF_SPARKLE_FEED_URL=$HF_SPARKLE_FEED_URL"); fi
if [[ -n "${HF_SPARKLE_PUBLIC_KEY:-}" ]]; then SPARKLE_SETTINGS+=("HF_SPARKLE_PUBLIC_KEY=$HF_SPARKLE_PUBLIC_KEY"); fi

if [[ $DRY_RUN -eq 1 ]]; then
    echo "=== DRY RUN: Homefellow macOS Release DMG ==="
    echo "  version:      $VERSION (build $BUILD_NUMBER)"
    echo "  target:       $RUST_TARGET ($XCODE_ARCH)"
    echo "  mailbox:      $MAILBOX"
    echo "  wake_relay:   ${WAKE_RELAY:-<unset>}"
    echo "  model_base:   $MODEL_BASE"
    echo "  entitlements: $ENTITLEMENTS (+ iCloud Documents and $APP_LINKS from the profile)"
    echo "  profile:      $PROFILE$([[ -f "$PROFILE" ]] || echo ' (MISSING)')"
    echo "  sparkle:      feed ${HF_SPARKLE_FEED_URL:-<xcconfig>}, key ${HF_SPARKLE_PUBLIC_KEY:-<xcconfig>}"
    echo "  sign_id:      ${MACOS_SIGN_IDENTITY:-<MACOS_SIGN_IDENTITY>}"
    echo "  notarize:     $([[ $NO_NOTARIZE -eq 1 ]] && echo disabled || echo enabled)"
    echo "  output_dmg:   $DMG_PATH"
    exit 0
fi

[[ "$(uname -s)" == Darwin ]] || { echo "release-dmg.sh: must run on macOS (use --dry-run on Linux)" >&2; exit 1; }
[[ -n "${MACOS_SIGN_IDENTITY:-}" ]] || { echo "release-dmg.sh: set MACOS_SIGN_IDENTITY (Developer ID Application)" >&2; exit 1; }
[[ -f "$ENTITLEMENTS" ]] || { echo "release-dmg.sh: missing entitlements file $ENTITLEMENTS" >&2; exit 1; }

# iCloud Documents (automatic backups): a Developer ID app may use it only with a profile that allows it, embedded.
HAS_ICLOUD=0
HAS_LINKS=0
TEAM=""
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
if [[ -f "$PROFILE" ]]; then
    security cms -D -i "$PROFILE" > "$WORK/profile.plist" 2>/dev/null \
        || { echo "release-dmg.sh: can't read the profile $PROFILE" >&2; exit 1; }
    pb() { /usr/libexec/PlistBuddy -c "Print :$1" "$WORK/profile.plist" 2>/dev/null; }
    TEAM="$(pb TeamIdentifier:0)"
    [[ "$TEAM" =~ ^[A-Z0-9]{10}$ ]] || { echo "release-dmg.sh: the profile has no team" >&2; exit 1; }
    [[ "$(pb Entitlements:com.apple.application-identifier)" == "$TEAM.$APP_ID" ]] \
        || { echo "release-dmg.sh: the profile is not for $APP_ID" >&2; exit 1; }
    [[ "$MACOS_SIGN_IDENTITY" != *"("*")"* || "$MACOS_SIGN_IDENTITY" == *"($TEAM)"* ]] \
        || { echo "release-dmg.sh: the profile's team ($TEAM) is not the signing identity's" >&2; exit 1; }
    expires="$(sed -n '/<key>ExpirationDate<\/key>/{n;s/.*<date>\([^<]*\)<\/date>.*/\1/p;q;}' "$WORK/profile.plist")"
    (( $(date -j -u -f '%Y-%m-%dT%H:%M:%SZ' "$expires" +%s 2>/dev/null || echo 0) > $(date +%s) )) \
        || { echo "release-dmg.sh: the profile has expired" >&2; exit 1; }
    grep -q "$ICLOUD_CONTAINER" <<<"$(pb Entitlements:com.apple.developer.icloud-container-identifiers || true)" && HAS_ICLOUD=1
    grep -q "applinks:" <<<"$(pb Entitlements:com.apple.developer.associated-domains || true)" && HAS_LINKS=1
fi
if (( HAS_ICLOUD == 0 )); then
    echo "MISSING: a Developer ID profile for $APP_ID with iCloud Documents ($ICLOUD_CONTAINER) at $PROFILE: no automatic backups" >&2
    if [[ "$ALLOW_NO_ICLOUD" != 1 ]]; then
        echo "release-dmg.sh: refusing to build a release without it (docs/releases.md); MACOS_ALLOW_NO_ICLOUD=1 for a local test build only" >&2
        exit 1
    fi
    echo "WARNING: MACOS_ALLOW_NO_ICLOUD=1: this build makes no automatic backups" >&2
fi

if [[ $NO_NOTARIZE -eq 0 ]]; then
    if [[ -z "${NOTARY_KEYCHAIN_PROFILE:-}" ]]; then
        for v in ASC_KEY_ID ASC_ISSUER_ID ASC_PRIVATE_KEY_PATH; do
            [[ -n "${!v:-}" ]] || {
                echo "release-dmg.sh: set NOTARY_KEYCHAIN_PROFILE or ASC_KEY_ID/ASC_ISSUER_ID/ASC_PRIVATE_KEY_PATH (or --no-notarize)" >&2
                exit 1
            }
        done
    fi
fi

export PATH="/usr/bin:/bin:/usr/sbin:/sbin:$HOME/.cargo/bin:/opt/homebrew/bin"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target/app-macos}"
export MACOSX_DEPLOYMENT_TARGET=15.0
export CARGO_PROFILE_RELEASE_DEBUG=0

echo "==> 1. Building homefellow-ffi ($RUST_TARGET, Release, no FileKeyStore)"
sh "$APP_DIR/scripts/build-ffi.sh" "$RUST_TARGET"

echo "==> 2. Generating Xcode project & building Release Homefellow.app"
(cd "$APP_DIR" && xcodegen generate --quiet)
DERIVED="$APP_DIR/build-release-$ARCH"
rm -rf "$DERIVED"
xcodebuild -quiet \
    -project "$APP_DIR/Homefellow.xcodeproj" \
    -scheme Homefellow \
    -configuration Release \
    -destination "platform=macOS,arch=$XCODE_ARCH" \
    -derivedDataPath "$DERIVED" \
    ARCHS="$XCODE_ARCH" \
    ONLY_ACTIVE_ARCH=NO \
    CURRENT_PROJECT_VERSION="$BUILD_NUMBER" \
    MARKETING_VERSION="$VERSION" \
    HF_MAILBOX_ADDRESS="$MAILBOX" \
    HF_WAKE_RELAY="$WAKE_RELAY" \
    HF_MODEL_BASE_URL="$MODEL_BASE" \
    HF_BUILD_LABEL="$BUILD_LABEL" \
    ${SPARKLE_SETTINGS[@]+"${SPARKLE_SETTINGS[@]}"} \
    CODE_SIGNING_ALLOWED=NO \
    COMPILER_INDEX_STORE_ENABLE=NO \
    build

APP_BUNDLE="$DERIVED/Build/Products/Release/Homefellow.app"
[[ -d "$APP_BUNDLE" ]] || { echo "release-dmg.sh: built app bundle missing at $APP_BUNDLE" >&2; exit 1; }

echo "==> 3. Release leak & compliance checks"
python3 "$APP_DIR/../../scripts/build_paths.py" check "$APP_BUNDLE/Contents/MacOS/Homefellow"
for forbidden in FileKeyStore HFPreview HFMacSnapshotDir HFSeedMailbox; do
    if find "$APP_BUNDLE" -type f -exec grep -l "$forbidden" {} + 2>/dev/null | head -1 | grep -q .; then
        echo "FAIL: Release macOS bundle contains forbidden symbol '$forbidden'" >&2
        exit 1
    fi
done
if ! find "$APP_BUNDLE" -type f -exec grep -l "KeychainStore" {} + 2>/dev/null | head -1 | grep -q .; then
    echo "FAIL: Release macOS bundle is missing KeychainStore" >&2
    exit 1
fi
[[ -f "$APP_BUNDLE/Contents/Resources/PrivacyInfo.xcprivacy" ]] || {
    echo "FAIL: Release macOS bundle is missing Contents/Resources/PrivacyInfo.xcprivacy" >&2
    exit 1
}
# Sparkle: the framework is in, and the app names an https appcast and a 32-byte EdDSA key (else it never updates).
info() { /usr/libexec/PlistBuddy -c "Print :$1" "$APP_BUNDLE/Contents/Info.plist" 2>/dev/null; }
python3 -IB "$ROOT/apps/apple/channel.py" production "$MAILBOX" "$APP_BUNDLE/Contents/Info.plist"
SPARKLE="$APP_BUNDLE/Contents/Frameworks/Sparkle.framework"
[[ -d "$SPARKLE" ]] || { echo "FAIL: Release macOS bundle is missing Sparkle.framework" >&2; exit 1; }
[[ "$(info SUFeedURL)" == https://* ]] || { echo "FAIL: SUFeedURL is not an https address" >&2; exit 1; }
[[ "$(info SUPublicEDKey | base64 -D 2>/dev/null | wc -c | tr -d ' ')" == 32 ]] || {
    echo "FAIL: SUPublicEDKey is unset or not a 32-byte EdDSA key (HF_SPARKLE_PUBLIC_KEY in Config/Homefellow.xcconfig)" >&2
    exit 1
}
if [[ $NO_NOTARIZE -eq 0 ]]; then
    # sign_update uses this same Keychain account. A different valid key would strand every installation.
    SPARKLE_BIN="$DERIVED/SourcePackages/artifacts/sparkle/Sparkle/bin"
    SIGN_UPDATE="$SPARKLE_BIN/sign_update"
    [[ -x "$SIGN_UPDATE" ]] || { echo "FAIL: Sparkle's sign_update is missing at $SIGN_UPDATE" >&2; exit 1; }
    signer_key="$("$SPARKLE_BIN/generate_keys" -p)" || {
        echo "FAIL: Cannot read the Sparkle update signer's public key from this Mac's Keychain" >&2
        exit 1
    }
    [[ -n "$signer_key" && "$signer_key" == "$(info SUPublicEDKey)" ]] || {
        echo "FAIL: The app's SUPublicEDKey does not match this Mac's Sparkle update signer" >&2
        exit 1
    }
fi
[[ "$(info NSUbiquitousContainers:$ICLOUD_CONTAINER:NSUbiquitousContainerName)" == Homefellow ]] \
    || { echo "FAIL: Info.plist lacks the iCloud Drive folder ($ICLOUD_CONTAINER)" >&2; exit 1; }

echo "==> 4. Signing Homefellow.app (Hardened Runtime + secure timestamp)"
# The app's entitlements: the committed ones, plus iCloud Documents with the team's identifiers from the profile.
cp "$ENTITLEMENTS" "$WORK/entitlements.plist"
if (( HAS_ICLOUD == 1 )); then
    e() { /usr/libexec/PlistBuddy -c "$1" "$WORK/entitlements.plist" >/dev/null; }
    e "Add :com.apple.application-identifier string $TEAM.$APP_ID"
    e "Add :com.apple.developer.team-identifier string $TEAM"
    e "Add :com.apple.developer.icloud-container-identifiers array"
    e "Add :com.apple.developer.icloud-container-identifiers:0 string $ICLOUD_CONTAINER"
    e "Add :com.apple.developer.ubiquity-container-identifiers array"
    e "Add :com.apple.developer.ubiquity-container-identifiers:0 string $ICLOUD_CONTAINER"
    e "Add :com.apple.developer.icloud-services array"
    e "Add :com.apple.developer.icloud-services:0 string CloudDocuments"
    e "Add :com.apple.developer.icloud-container-environment string Production"
    if (( HAS_LINKS == 1 )); then
        e "Add :com.apple.developer.associated-domains array"
        e "Add :com.apple.developer.associated-domains:0 string $APP_LINKS"
    fi
    cp "$PROFILE" "$APP_BUNDLE/Contents/embedded.provisionprofile"
fi
if (( HAS_LINKS == 0 )); then
    echo "WARNING: the profile doesn't allow the associated domain ($APP_LINKS): web invite links open the browser, not Homefellow" >&2
fi
# Sparkle's pieces first, inside out, each with its own (no) entitlements; never --deep, which would give them the app's.
sign() { codesign --force --options runtime --timestamp --sign "$MACOS_SIGN_IDENTITY" "$@"; }
for piece in "$SPARKLE"/Versions/B/XPCServices/Installer.xpc "$SPARKLE"/Versions/B/Autoupdate "$SPARKLE"/Versions/B/Updater.app; do
    if [[ -e "$piece" ]]; then sign "$piece"; fi
done
if [[ -e "$SPARKLE/Versions/B/XPCServices/Downloader.xpc" ]]; then
    sign --preserve-metadata=entitlements "$SPARKLE/Versions/B/XPCServices/Downloader.xpc"
fi
sign "$SPARKLE"
sign --entitlements "$WORK/entitlements.plist" "$APP_BUNDLE"
codesign --verify --deep --strict --verbose=2 "$APP_BUNDLE"
codesign -d --entitlements :- "$APP_BUNDLE" > "$WORK/signed.plist" 2>/dev/null
if (( HAS_ICLOUD == 1 )); then
    [[ "$(/usr/libexec/PlistBuddy -c 'Print :com.apple.developer.ubiquity-container-identifiers:0' "$WORK/signed.plist" 2>/dev/null)" == "$ICLOUD_CONTAINER" ]] \
        || { echo "FAIL: the signature lacks iCloud Documents" >&2; exit 1; }
fi

echo "==> 5. Packaging $DMG_NAME"
mkdir -p "$WORK/dmg" "$OUT_DIR"
cp -R "$APP_BUNDLE" "$WORK/dmg/Homefellow.app"
ln -s /Applications "$WORK/dmg/Applications"
rm -f "$DMG_PATH"
hdiutil create -volname "Homefellow $VERSION" -srcfolder "$WORK/dmg" -ov -format UDZO "$DMG_PATH" >/dev/null
codesign --force --timestamp --sign "$MACOS_SIGN_IDENTITY" "$DMG_PATH"

if [[ $NO_NOTARIZE -eq 0 ]]; then
    echo "==> 6. Submitting to Apple Notary Service (waiting for completion)"
    if [[ -n "${NOTARY_KEYCHAIN_PROFILE:-}" ]]; then
        xcrun notarytool submit "$DMG_PATH" --keychain-profile "$NOTARY_KEYCHAIN_PROFILE" --wait
    else
        xcrun notarytool submit "$DMG_PATH" \
            --key "$ASC_PRIVATE_KEY_PATH" \
            --key-id "$ASC_KEY_ID" \
            --issuer "$ASC_ISSUER_ID" \
            --wait
    fi
    echo "==> 7. Stapling ticket & verifying Gatekeeper"
    xcrun stapler staple "$DMG_PATH"
    xcrun stapler validate "$DMG_PATH"
    spctl --assess --type open --context context:primary-signature --verbose "$DMG_PATH"

    # The appcast's signature for this DMG, made with the private key in this Mac's Keychain (Sparkle's
    # generate_keys put it there). Nothing is published: pass it to scripts/generate-appcast.py --ed-signature.
    echo "==> 8. Signing the update for the appcast (Sparkle EdDSA)"
    "$SIGN_UPDATE" "$DMG_PATH" | tee "$OUT_DIR/$DMG_NAME.sparkle.txt"
fi

(cd "$OUT_DIR" && shasum -a 256 Homefellow-*.dmg > SHA256SUMS.txt)
echo "OK: built $DMG_PATH"
cat "$OUT_DIR/SHA256SUMS.txt"
