#!/usr/bin/env bash
# Builds the iOS app for phones (Release), signs it with the provisioning profile for org.homefellow.app
# (Ad Hoc by default, or App Store Connect for TestFlight/App Store), checks the result and, with `release`,
# publishes an Ad Hoc build to the existing Homefellow entry on App Shelf. Runs on a Mac, from the copy
# apps/ios/scripts/release.sh makes (which calls it). Built unsigned, then signed here with the profile
# embedded; nothing is installed into ~/Library.
#
#   scripts/release-mac.sh build     the signed .ipa, in app-release/ at the top of the copy
#   scripts/release-mac.sh release   the same, then published (requires IOS_EXPORT_METHOD=ad-hoc)
#
# It creates and changes nothing with Apple. Secrets are used only by path and never printed:
#   HOMEFELLOW_CONFIG_DIR               default ~/.config/homefellow: the profile (ios-homefellow.mobileprovision),
#                                       App Shelf's publisher token (app-shelf-publisher.token, release only)
#   HOMEFELLOW_SHARED_APPLE_CONFIG_DIR  default ~/.config/apple-distribution: the distribution identity
#                                       (ios-distribution-certificate.p12 and .password)
#   HF_MAILBOX_ADDRESS, HF_MODEL_BASE_URL, HF_BUILD_LABEL
#                                       baked into Info.plist (apps/ios/scripts/release.sh sets them; https only)
#   APP_SHELF_BASE_URL                  App Shelf's address (release only)
#   APP_SOURCE_REVISION                 the commit built (required; apps/ios/scripts/release.sh sets it)
#   IOS_BUILD_NUMBER                    default the UTC time as YYYYMMDDHHMM; must be higher than any
#                                       Homefellow build published before
#   IOS_APS_ENVIRONMENT                 optional: production or development (empty by default); when set, adds
#                                       <key>aps-environment</key> to entitlements and checks the profile allows it
#   IOS_EXPORT_METHOD                   default ad-hoc; set app-store-connect for TestFlight/App Store profiles
#   IOS_SHARE_PROFILE                   default $HOMEFELLOW_CONFIG_DIR/ios-homefellow-share.mobileprovision: the share
#                                       extension's profile (org.homefellow.app.ShareExtension, with the app group)
#   IOS_ALLOW_MISSING_CAPABILITIES      1 only for an early internal build: lets the build go without iCloud Documents
#                                       (no automatic backups) or without the share extension, saying so loudly.
#                                       Otherwise the profiles must allow both, or the build stops.
set -euo pipefail

readonly APP_ID='org.homefellow.app'
readonly SHARE_APP_ID='org.homefellow.app.ShareExtension'
readonly APP_GROUP='group.org.homefellow.app'
readonly ICLOUD_CONTAINER='iCloud.org.homefellow.app'
readonly HOST_LOCK='/tmp/native-build-host.lock'
readonly WWDR_G3_SHA256='dcf21878c77f4198e4b4614f03d696d89c66c66008d4244e1b99161aac91601f'
readonly MAX_APP_SHELF_BYTES=$((95 * 1024 * 1024))
readonly HTTPS_ADDRESS='^https://[A-Za-z0-9.-]+(:[0-9]+)?(/[A-Za-z0-9._~/-]*)?$'

# The system's tools first (Homebrew's OpenSSL can't read the signing file), then Rust and xcodegen.
export PATH="/usr/bin:/bin:/usr/sbin:/sbin:$HOME/.cargo/bin:/opt/homebrew/bin"

[[ "$(uname -s)" == Darwin ]] || { echo 'This runs on the Mac.' >&2; exit 1; }
mode="${1:-}"
[[ "$mode" == build || "$mode" == release ]] || { echo 'usage: release-mac.sh build|release' >&2; exit 64; }
app_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
root="$(cd "$app_dir/../.." && pwd)"
# Inside the copy, kept by apps/ios/scripts/release.sh's sync.
out_dir="$root/app-release"

config_dir="${HOMEFELLOW_CONFIG_DIR:-$HOME/.config/homefellow}"
apple_dir="${HOMEFELLOW_SHARED_APPLE_CONFIG_DIR:-$HOME/.config/apple-distribution}"
certificate_source="$apple_dir/ios-distribution-certificate.p12"
certificate_password_file="$apple_dir/ios-distribution-certificate.password"
profile_source="$config_dir/ios-homefellow.mobileprovision"
share_profile_source="${IOS_SHARE_PROFILE:-$config_dir/ios-homefellow-share.mobileprovision}"
token_file="$config_dir/app-shelf-publisher.token"

mailbox="${HF_MAILBOX_ADDRESS:-}"
wake_relay="${HF_WAKE_RELAY:-}"
model_base="${HF_MODEL_BASE_URL:-}"
label="${HF_BUILD_LABEL:-}"
python3 -IB "$root/apps/apple/channel.py" production "$mailbox"
# A release build takes https mailboxes only (Core/RustRunner.swift); one baked in must be one it takes.
[[ "$mailbox" =~ $HTTPS_ADDRESS ]] || { echo 'HF_MAILBOX_ADDRESS must be an https address.' >&2; exit 64; }
[[ -z "$wake_relay" || "$wake_relay" =~ $HTTPS_ADDRESS ]] || { echo 'HF_WAKE_RELAY must be an https address.' >&2; exit 64; }
[[ -z "$model_base" || "$model_base" =~ $HTTPS_ADDRESS ]] || { echo 'HF_MODEL_BASE_URL must be an https address.' >&2; exit 64; }
[[ "$label" =~ ^[a-z0-9-]{0,20}$ ]] || { echo 'HF_BUILD_LABEL must be a short lowercase word.' >&2; exit 64; }
revision="${APP_SOURCE_REVISION:-}"
[[ "$revision" =~ ^[a-f0-9]{40}$ ]] || { echo 'APP_SOURCE_REVISION must be a commit id.' >&2; exit 64; }
build_number="${IOS_BUILD_NUMBER:-}"
[[ -n "$build_number" ]] || build_number="$(date -u +%Y%m%d%H%M)"
[[ "$build_number" =~ ^[0-9]{1,18}$ ]] || { echo 'IOS_BUILD_NUMBER must be 1 to 18 digits.' >&2; exit 64; }
aps_env="${IOS_APS_ENVIRONMENT:-}"
allow_missing="${IOS_ALLOW_MISSING_CAPABILITIES:-}"
[[ -z "$allow_missing" || "$allow_missing" == 1 ]] || { echo 'IOS_ALLOW_MISSING_CAPABILITIES must be empty or 1.' >&2; exit 64; }
[[ -z "$aps_env" || "$aps_env" == production || "$aps_env" == development ]] \
  || { echo 'IOS_APS_ENVIRONMENT must be empty, production, or development.' >&2; exit 64; }
# A wake relay with no push entitlement: the phone can never get a token, so it would register nowhere (Core/Phone/Waking.swift).
[[ -z "$wake_relay" || -n "$aps_env" ]] \
  || { echo 'HF_WAKE_RELAY is set but IOS_APS_ENVIRONMENT is not: without aps-environment the phone gets no push token.' >&2; exit 64; }
[[ -n "$wake_relay" || -z "$aps_env" ]] \
  || echo 'NOTE: IOS_APS_ENVIRONMENT is set but HF_WAKE_RELAY is empty: the app registers with no relay and is never woken.'
export_method="${IOS_EXPORT_METHOD:-ad-hoc}"
[[ "$export_method" == ad-hoc || "$export_method" == app-store-connect ]] \
  || { echo 'IOS_EXPORT_METHOD must be ad-hoc or app-store-connect.' >&2; exit 64; }
base_url=""
if [[ "$mode" == release ]]; then
  [[ "$export_method" == ad-hoc ]] || { echo 'App Shelf publishing (release) requires IOS_EXPORT_METHOD=ad-hoc.' >&2; exit 64; }
  base_url="${APP_SHELF_BASE_URL:-}"
  base_url="${base_url%/}"
  [[ "$base_url" =~ ^https://[A-Za-z0-9.-]+$ ]] || { echo 'Set APP_SHELF_BASE_URL to App Shelf https address.' >&2; exit 64; }
fi

inputs=("$certificate_source" "$certificate_password_file" "$profile_source")
[[ -f "$share_profile_source" ]] && inputs+=("$share_profile_source")
[[ "$mode" == release ]] && inputs+=("$token_file")
for input in "${inputs[@]}"; do
  [[ -f "$input" ]] || { echo "Missing protected input: $input" >&2; exit 1; }
  mode_bits="$(stat -f '%Lp' "$input")"
  if (( 8#$mode_bits & 077 )); then echo "Protected input has unsafe permissions: $input" >&2; exit 1; fi
done

# The build number must be higher than the last Homefellow build published, so the phone installs it over what it has.
previous=0
for handoff in "$config_dir/latest-install.md" "$out_dir/latest-install.md"; do
  [[ -f "$handoff" ]] || continue
  n="$(sed -n 's/^- Build: `\([0-9]*\)`.*/\1/p' "$handoff" | head -1)"
  [[ -n "$n" ]] && (( n > previous )) && previous="$n"
done
if (( build_number <= previous )); then
  echo "Build number $build_number is not higher than the last published, $previous." >&2
  exit 1
fi

if [[ -z "${HOMEFELLOW_APP_LOCKED:-}" ]]; then
  echo "Waiting for the Mac's native build lock"
  exec /usr/bin/lockf -k "$HOST_LOCK" /usr/bin/env HOMEFELLOW_APP_LOCKED=1 IOS_BUILD_NUMBER="$build_number" \
    IOS_APS_ENVIRONMENT="$aps_env" IOS_EXPORT_METHOD="$export_method" IOS_ALLOW_MISSING_CAPABILITIES="$allow_missing" \
    HF_WAKE_RELAY="$wake_relay" IOS_SHARE_PROFILE="${IOS_SHARE_PROFILE:-}" \
    HOMEFELLOW_CONFIG_DIR="$config_dir" HOMEFELLOW_SHARED_APPLE_CONFIG_DIR="$apple_dir" bash "$0" "$mode"
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/homefellow-app.XXXXXX")"
chmod 700 "$work"
keychain="$work/app.keychain-db"
keychain_password="$(uuidgen)"
original_keychains="$work/original-keychains.txt"

restore_keychains() {
  [[ -f "$original_keychains" ]] || return 0
  set --
  while IFS= read -r k; do k="${k#*\"}"; k="${k%\"*}"; [[ -z "$k" ]] || set -- "$@" "$k"; done < "$original_keychains"
  [[ "$#" -eq 0 ]] || security list-keychains -d user -s "$@"
}
cleanup() {
  local code=$?
  trap - EXIT
  set +e
  restore_keychains
  security delete-keychain "$keychain" >/dev/null 2>&1
  rm -rf "$work"
  exit "$code"
}
trap cleanup EXIT

# The profile: which team, that it's for org.homefellow.app, matches IOS_EXPORT_METHOD, not expired. Its device list
# is counted, never printed.
security cms -D -i "$profile_source" > "$work/profile.plist" 2>/dev/null
pb() { /usr/libexec/PlistBuddy -c "Print :$1" "$work/profile.plist" 2>/dev/null; }
team="$(pb TeamIdentifier:0)"
profile_app_id="$(pb Entitlements:application-identifier)"
profile_uuid="$(pb UUID)"
[[ "$team" =~ ^[A-Z0-9]{10}$ ]] || { echo 'The profile has no team.' >&2; exit 1; }
[[ "$profile_app_id" == "$team.$APP_ID" ]] || { echo "The profile is not for $APP_ID." >&2; exit 1; }
devices="$(pb ProvisionedDevices | grep -c '^ ' || true)"
beta_reports="$(pb Entitlements:beta-reports-active || true)"
if [[ "$export_method" == ad-hoc ]]; then
  (( devices > 0 )) || { echo 'The profile is not an Ad Hoc profile with devices.' >&2; exit 1; }
else
  (( devices == 0 )) || { echo 'The profile lists ProvisionedDevices; expected an App Store Connect profile.' >&2; exit 1; }
  [[ "$(pb ProvisionsAllDevices || true)" != true ]] || { echo 'The profile is Enterprise; expected an App Store Connect profile.' >&2; exit 1; }
fi
expires="$(sed -n '/<key>ExpirationDate<\/key>/{n;s/.*<date>\([^<]*\)<\/date>.*/\1/p;q;}' "$work/profile.plist")"
expires_epoch="$(date -j -u -f '%Y-%m-%dT%H:%M:%SZ' "$expires" +%s 2>/dev/null || echo 0)"
(( expires_epoch > $(date +%s) )) || { echo 'The profile has expired.' >&2; exit 1; }
# Keychain items go in the app's own group, which the profile must allow (it may allow the team's every group).
groups="$(pb Entitlements:keychain-access-groups)"
grep -Eq "^ +($team\\.\\*|$team\\.$APP_ID)\$" <<<"$groups" || { echo "The profile doesn't allow the app's Keychain group." >&2; exit 1; }
if [[ -n "$aps_env" ]]; then
  profile_aps="$(pb Entitlements:aps-environment || true)"
  [[ "$profile_aps" == "$aps_env" ]] || { echo "The profile's aps-environment (${profile_aps:-none}) does not match IOS_APS_ENVIRONMENT=$aps_env." >&2; exit 1; }
fi
if [[ "$export_method" == ad-hoc ]]; then
  echo "Profile: for $APP_ID, Ad Hoc, $devices devices, expires $expires${aps_env:+, aps=$aps_env}"
else
  echo "Profile: for $APP_ID, App Store Connect, expires $expires${aps_env:+, aps=$aps_env}"
fi

# The Rust library for phones: the core with Ask's agent and the small model (both always on for iOS,
# crates/core/Cargo.toml), without the file key store. Its own target folder, as build.sh's.
export CARGO_TARGET_DIR="$root/target/app-ios"
export IPHONEOS_DEPLOYMENT_TARGET=18.0
export CARGO_PROFILE_RELEASE_DEBUG=0
sh "$app_dir/scripts/build-ffi.sh" aarch64-apple-ios

# The build, unsigned, for phones. The addresses and label go in as build settings, over the xcconfig's.
echo "== app $build_number"
(cd "$app_dir" && xcodegen generate --quiet)
settings=(CURRENT_PROJECT_VERSION="$build_number" HF_MAILBOX_ADDRESS="$mailbox" HF_WAKE_RELAY="$wake_relay" HF_PUSH_ENVIRONMENT="$aps_env"
  HF_MODEL_BASE_URL="$model_base" HF_BUILD_LABEL="$label" CODE_SIGNING_ALLOWED=NO COMPILER_INDEX_STORE_ENABLE=NO)
# Release compiles without DEBUG: the -HF switches, the Riveras' seed, the gallery and plain-http mailboxes
# (CoreRunner's httpsOnly) are all behind `#if DEBUG`.
conditions="$(xcodebuild -project "$app_dir/Homefellow.xcodeproj" -target Homefellow -configuration Release \
  -sdk iphoneos -showBuildSettings "${settings[@]}" 2>/dev/null | sed -n 's/^ *SWIFT_ACTIVE_COMPILATION_CONDITIONS = //p')"
if grep -qw DEBUG <<<"$conditions"; then echo 'The Release configuration compiles with DEBUG.' >&2; exit 1; fi
xcodebuild -quiet \
  -project "$app_dir/Homefellow.xcodeproj" -scheme Homefellow -configuration Release \
  -sdk iphoneos -destination 'generic/platform=iOS' -derivedDataPath "$work/DerivedData" \
  "${settings[@]}" build
built="$work/DerivedData/Build/Products/Release-iphoneos/Homefellow.app"
[[ -d "$built" ]] || { echo 'The build made no app.' >&2; exit 1; }

python3 -IB "$root/apps/apple/channel.py" production "$mailbox" "$built/Info.plist"
python3 "$root/scripts/build_paths.py" check "$built/Homefellow"

# What must and mustn't be in a phone build (build.sh checks the same of the simulator's).
holds() { find "$built" -type f -exec grep -l "$1" {} + 2>/dev/null | head -1 | grep -q .; }
for word in FileKeyStore HFPreview HFSeedMailbox HFPlace "At the largest text size" "setting the Riveras up"; do
  if holds "$word"; then echo "The phone build holds \"$word\"." >&2; exit 1; fi
done
for word in KeychainStore llama_model_load ggml_metal; do
  holds "$word" || { echo "The phone build lacks \"$word\"." >&2; exit 1; }
done
lipo -info "$built/Homefellow" | grep -q 'arm64$' || { echo 'The app is not for arm64 phones.' >&2; exit 1; }

# A keychain of its own for the identity, added to the search list only while signing.
security list-keychains -d user > "$original_keychains"
security create-keychain -p "$keychain_password" "$keychain"
security set-keychain-settings -lut 3600 "$keychain"
security unlock-keychain -p "$keychain_password" "$keychain"
# Apple's intermediate, pinned by checksum, so the identity is seen as valid.
wwdr="${IOS_WWDR_G3_CERTIFICATE_PATH:-$HOME/.local/share/apple-pki/AppleWWDRCAG3.cer}"
[[ -f "$wwdr" ]] || { echo "Apple's WWDR G3 intermediate is missing: $wwdr" >&2; exit 1; }
[[ "$(shasum -a 256 "$wwdr" | awk '{print $1}')" == "$WWDR_G3_SHA256" ]] || { echo 'WWDR G3 checksum mismatch.' >&2; exit 1; }
security import "$wwdr" -k "$keychain" >/dev/null
security import "$certificate_source" -P "$(tr -d '\r\n' < "$certificate_password_file")" -A -k "$keychain" >/dev/null
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$keychain_password" "$keychain" >/dev/null
set --
while IFS= read -r k; do k="${k#*\"}"; k="${k%\"*}"; [[ -z "$k" ]] || set -- "$@" "$k"; done < "$original_keychains"
security list-keychains -d user -s "$keychain" "$@"
identity="$(security find-identity -v -p codesigning "$keychain" | awk '/"(Apple|iPhone) Distribution/ {print $2; exit}')"
[[ "$identity" =~ ^[A-F0-9]{40}$ ]] || { echo 'No distribution identity in the protected file.' >&2; exit 1; }

# Check optional profile capabilities (App Group for ShareExtension, Associated Domains for Universal Links).
profile_app_groups="$(pb Entitlements:com.apple.security.application-groups || true)"
has_app_group=0
if grep -q "$APP_GROUP" <<<"$profile_app_groups"; then
  has_app_group=1
fi
profile_domains="$(pb Entitlements:com.apple.developer.associated-domains || true)"
has_applinks=0
if [[ -n "$profile_domains" ]]; then
  has_applinks=1
fi
profile_icloud="$(pb Entitlements:com.apple.developer.icloud-container-identifiers || true)"
has_icloud_docs=0
if grep -q "$ICLOUD_CONTAINER" <<<"$profile_icloud"; then
  has_icloud_docs=1
fi
# What every build people install must have: iCloud Documents (automatic backups, Core/Phone/Backups.swift) and the
# share extension with its app group (Share → Homefellow). Missing either stops the build, unless an early internal
# build says IOS_ALLOW_MISSING_CAPABILITIES=1.
missing=()
(( has_icloud_docs == 1 )) || missing+=("iCloud Documents ($ICLOUD_CONTAINER) in the app's profile: no automatic backups")
(( has_app_group == 1 )) || missing+=("the app group $APP_GROUP in the app's profile: no Share → Homefellow")
[[ -f "$share_profile_source" ]] || missing+=("the share extension's profile ($share_profile_source): no Share → Homefellow")
if (( ${#missing[@]} > 0 )); then
  for m in "${missing[@]}"; do echo "MISSING: $m" >&2; done
  if [[ "$allow_missing" != 1 ]]; then
    echo 'Refusing to build a release without them (docs/releases.md, "Capabilities every iPhone build carries").' >&2
    echo 'For an early internal build only: IOS_ALLOW_MISSING_CAPABILITIES=1.' >&2
    exit 1
  fi
  echo 'WARNING: IOS_ALLOW_MISSING_CAPABILITIES=1: this build ships without the above.' >&2
fi

# Signed with the least the app needs: the app id and team, its own Keychain group (as Xcode would sign it), no
# debugger. App Groups, Associated Domains, iCloud Documents, push (aps-environment), and TestFlight
# (beta-reports-active) are included automatically when permitted by the provisioning profile.
{
  cat <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>application-identifier</key><string>$team.$APP_ID</string>
  <key>com.apple.developer.team-identifier</key><string>$team</string>
  <key>keychain-access-groups</key><array><string>$team.$APP_ID</string></array>
  <key>get-task-allow</key><false/>
PLIST
  if (( has_app_group == 1 )); then
    echo "  <key>com.apple.security.application-groups</key><array><string>$APP_GROUP</string></array>"
  fi
  if (( has_applinks == 1 )); then
    echo '  <key>com.apple.developer.associated-domains</key><array><string>applinks:homefellow.org</string></array>'
  fi
  if (( has_icloud_docs == 1 )); then
    echo "  <key>com.apple.developer.icloud-container-identifiers</key><array><string>$ICLOUD_CONTAINER</string></array>"
    echo '  <key>com.apple.developer.icloud-services</key><array><string>CloudDocuments</string></array>'
    echo "  <key>com.apple.developer.ubiquity-container-identifiers</key><array><string>$ICLOUD_CONTAINER</string></array>"
    echo '  <key>com.apple.developer.icloud-container-environment</key><string>Production</string>'
  fi
  if [[ "$export_method" == app-store-connect && "$beta_reports" == true ]]; then
    echo '  <key>beta-reports-active</key><true/>'
  fi
  if [[ -n "$aps_env" ]]; then
    echo "  <key>aps-environment</key><string>$aps_env</string>"
  fi
  echo '</dict></plist>'
} > "$work/entitlements.plist"
mkdir -p "$work/ipa/Payload"
cp -R "$built" "$work/ipa/Payload/"
app="$work/ipa/Payload/Homefellow.app"
# Pin the resolved Team-prefixed Keychain access group in Info.plist before signing (since xcodebuild ran unsigned).
/usr/libexec/PlistBuddy -c "Set :HFKeychainAccessGroup $team.$APP_ID" "$app/Info.plist" 2>/dev/null \
  || /usr/libexec/PlistBuddy -c "Add :HFKeychainAccessGroup string $team.$APP_ID" "$app/Info.plist"
share_ext="$app/PlugIns/HomefellowShare.appex"
if [[ -f "$share_profile_source" && -d "$share_ext" ]]; then
  security cms -D -i "$share_profile_source" > "$work/share-profile.plist" 2>/dev/null
  spb() { /usr/libexec/PlistBuddy -c "Print :$1" "$work/share-profile.plist" 2>/dev/null; }
  share_team="$(spb TeamIdentifier:0)"
  share_id="$(spb Entitlements:application-identifier)"
  [[ "$share_team" == "$team" ]] || { echo 'ShareExtension profile team does not match app profile.' >&2; exit 1; }
  [[ "$share_id" == "$team.$SHARE_APP_ID" ]] || { echo "ShareExtension profile is not for $SHARE_APP_ID." >&2; exit 1; }
  share_expires="$(sed -n '/<key>ExpirationDate<\/key>/{n;s/.*<date>\([^<]*\)<\/date>.*/\1/p;q;}' "$work/share-profile.plist")"
  share_expires_epoch="$(date -j -u -f '%Y-%m-%dT%H:%M:%SZ' "$share_expires" +%s 2>/dev/null || echo 0)"
  (( share_expires_epoch > $(date +%s) )) || { echo 'ShareExtension profile has expired.' >&2; exit 1; }
  grep -q "$APP_GROUP" <<<"$(spb Entitlements:com.apple.security.application-groups || true)" \
    || { echo "ShareExtension profile lacks $APP_GROUP." >&2; exit 1; }
  (( has_app_group == 1 )) || { echo "Main app profile must also include $APP_GROUP when bundling ShareExtension." >&2; exit 1; }
  cat > "$work/share-entitlements.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>application-identifier</key><string>$team.$SHARE_APP_ID</string>
  <key>com.apple.developer.team-identifier</key><string>$team</string>
  <key>com.apple.security.application-groups</key><array><string>$APP_GROUP</string></array>
  <key>get-task-allow</key><false/>
</dict></plist>
PLIST
  cp "$share_profile_source" "$share_ext/embedded.mobileprovision"
  codesign --force --sign "$identity" --keychain "$keychain" --entitlements "$work/share-entitlements.plist" \
    --timestamp=none --generate-entitlement-der "$share_ext" 2>/dev/null
  echo "Signed ShareExtension ($SHARE_APP_ID) with $APP_GROUP"
elif [[ -d "$share_ext" ]]; then
  # No ShareExtension profile, allowed only with IOS_ALLOW_MISSING_CAPABILITIES=1 (checked above): the extension
  # can't be signed, so it's left out, and said.
  echo 'WARNING: the share extension is left out of this build (no profile for it).' >&2
  rm -rf "$app/PlugIns"
else
  echo 'The build made no share extension (apps/ios/project.yml embeds HomefellowShare).' >&2
  exit 1
fi
# Xcode copied the shared speech framework with signing disabled. Its upstream
# ad hoc signature must be replaced before sealing the enclosing device app.
if [[ "${HOMEFELLOW_VOICE_LOCAL:-0}" == 1 ]]; then
  speech="$app/Frameworks/SherpaOnnxC.framework"
  [[ -f "$speech/SherpaOnnxC" ]] || { echo 'Missing local speech framework.' >&2; exit 1; }
  otool -L "$app/Homefellow" > "$work/libraries.txt"
  grep -Fq '@rpath/SherpaOnnxC.framework/SherpaOnnxC' "$work/libraries.txt" \
    || { echo 'The app is not linked to local speech.' >&2; exit 1; }
  codesign --force --sign "$identity" --keychain "$keychain" --timestamp=none "$speech"
  codesign --verify --strict "$speech"
  codesign -d --extract-certificates="$work/speech-cert-" "$speech" 2>/dev/null
fi
cp "$profile_source" "$app/embedded.mobileprovision"
codesign --force --sign "$identity" --keychain "$keychain" --entitlements "$work/entitlements.plist" \
  --timestamp=none --generate-entitlement-der "$app" 2>/dev/null
codesign --verify --deep --strict "$app"
if [[ "${HOMEFELLOW_VOICE_LOCAL:-0}" == 1 ]]; then
  # Compare the actual leaf certificates, independent of codesign display format.
  codesign -d --extract-certificates="$work/app-cert-" "$app" 2>/dev/null
  cmp -s "$work/app-cert-0" "$work/speech-cert-0" \
    || { echo 'The speech framework and app must use the same signing certificate.' >&2; exit 1; }
  echo 'Signed and verified local speech framework.'
fi

# Check what was made: Info.plist, PrivacyInfo, the signature, the profile.
[[ -f "$app/PrivacyInfo.xcprivacy" ]] || { echo 'App bundle lacks PrivacyInfo.xcprivacy.' >&2; exit 1; }
plist() { /usr/libexec/PlistBuddy -c "Print :$1" "$app/Info.plist" 2>/dev/null; }
[[ "$(plist CFBundleIdentifier)" == "$APP_ID" ]] || { echo 'Wrong bundle id.' >&2; exit 1; }
[[ "$(plist CFBundleVersion)" == "$build_number" ]] || { echo 'Wrong build number.' >&2; exit 1; }
[[ "$(plist CFBundleDisplayName)" == Homefellow ]] || { echo 'Wrong name on the phone.' >&2; exit 1; }
[[ "$(plist HFMailboxAddress)" == "$mailbox" ]] || { echo 'The mailbox was not baked in.' >&2; exit 1; }
[[ "$(plist HFWakeRelay || true)" == "$wake_relay" ]] || { echo 'The wake relay was not baked in.' >&2; exit 1; }
[[ "$(plist HFModelBaseURL)" == "$model_base" ]] || { echo 'The model address was not baked in.' >&2; exit 1; }
[[ "$(plist HFBuildLabel)" == "$label" ]] || { echo 'The build label was not baked in.' >&2; exit 1; }
if [[ -d "$share_ext" ]]; then
  [[ -f "$share_ext/PrivacyInfo.xcprivacy" ]] || { echo 'ShareExtension lacks PrivacyInfo.xcprivacy.' >&2; exit 1; }
  [[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$share_ext/Info.plist" 2>/dev/null)" == "$(plist CFBundleShortVersionString)" ]] \
    || { echo 'ShareExtension marketing version does not match app.' >&2; exit 1; }
  [[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$share_ext/Info.plist" 2>/dev/null)" == "$build_number" ]] \
    || { echo 'ShareExtension build number does not match app.' >&2; exit 1; }
fi
[[ "$(plist DTPlatformName)" == iphoneos ]] || { echo 'Not a phone build.' >&2; exit 1; }
for key in NSCalendarsFullAccessUsageDescription NSCalendarsWriteOnlyAccessUsageDescription \
    NSCameraUsageDescription NSFaceIDUsageDescription NSLocalNetworkUsageDescription; do
  [[ -n "$(plist "$key")" ]] || { echo "Info.plist lacks $key." >&2; exit 1; }
done
[[ "$(plist UIBackgroundModes:0)" == fetch ]] || { echo 'Info.plist lacks background fetch.' >&2; exit 1; }
[[ "$(plist BGTaskSchedulerPermittedIdentifiers:0)" == "$APP_ID.refresh" ]] || { echo 'Info.plist lacks the refresh task.' >&2; exit 1; }
version="$(plist CFBundleShortVersionString)"
codesign -d --entitlements :- "$app" > "$work/signed.plist" 2>/dev/null
sp() { /usr/libexec/PlistBuddy -c "Print :$1" "$work/signed.plist" 2>/dev/null; }
[[ "$(sp application-identifier)" == "$team.$APP_ID" ]] || { echo 'The signature is not for the app id.' >&2; exit 1; }
[[ "$(sp get-task-allow)" == false ]] || { echo 'The build allows a debugger.' >&2; exit 1; }
[[ "$(sp keychain-access-groups:0)" == "$team.$APP_ID" ]] || { echo 'The signature lacks the Keychain group.' >&2; exit 1; }
if (( has_icloud_docs == 1 )); then
  [[ "$(sp com.apple.developer.ubiquity-container-identifiers:0)" == "$ICLOUD_CONTAINER" ]] \
    || { echo 'The signature lacks iCloud Documents.' >&2; exit 1; }
  [[ "$(plist NSUbiquitousContainers:$ICLOUD_CONTAINER:NSUbiquitousContainerName)" == Homefellow ]] \
    || { echo "Info.plist lacks the iCloud Drive folder ($ICLOUD_CONTAINER)." >&2; exit 1; }
fi
if [[ "$allow_missing" != 1 ]]; then
  [[ -d "$share_ext" ]] || { echo 'The signed app lacks the share extension.' >&2; exit 1; }
fi
if [[ -n "$aps_env" ]]; then
  [[ "$(sp aps-environment)" == "$aps_env" ]] || { echo "The signature lacks aps-environment=$aps_env." >&2; exit 1; }
fi
if [[ "$export_method" == app-store-connect && "$beta_reports" == true ]]; then
  [[ "$(sp beta-reports-active)" == true ]] || { echo 'The signature lacks beta-reports-active.' >&2; exit 1; }
fi
security cms -D -i "$app/embedded.mobileprovision" > "$work/embedded.plist" 2>/dev/null
[[ "$(/usr/libexec/PlistBuddy -c 'Print :UUID' "$work/embedded.plist")" == "$profile_uuid" ]] \
  || { echo 'The embedded profile is not the one given.' >&2; exit 1; }

ipa_name="Homefellow-${revision:0:8}-$build_number.ipa"
(cd "$work/ipa" && /usr/bin/zip -qry "$work/$ipa_name" Payload)
ipa_bytes="$(stat -f '%z' "$work/$ipa_name")"
(( ipa_bytes > 0 && ipa_bytes <= MAX_APP_SHELF_BYTES )) || { echo "The IPA is empty or too large ($ipa_bytes bytes)." >&2; exit 1; }
mkdir -p "$out_dir"
chmod 700 "$out_dir"
ipa="$out_dir/$ipa_name"
mv "$work/$ipa_name" "$ipa"
ipa_sha="$(shasum -a 256 "$ipa" | awk '{print $1}')"
echo "Signed and checked: $ipa, $ipa_bytes bytes"
echo "  version $version, build $build_number${label:+, $label}; export $export_method${aps_env:+, aps $aps_env}; mailbox $mailbox; models ${model_base:-none}"
[[ "$mode" == release ]] || exit 0

# Publish. The token goes into a header file only curl reads; it is never on a command line or printed.
echo "== publish to App Shelf"
headers="$work/headers"
( umask 077; printf 'authorization: Bearer %s\n' "$(tr -d '\r\n' < "$token_file")" > "$headers" )
cat > "$work/release.json" <<JSON
{"artifactBytes":$ipa_bytes,"artifactFilename":"$ipa_name","artifactSha256":"$ipa_sha","backendLabel":"${label:-production}",
"buildNumber":"$build_number","bundleIdentifier":"$APP_ID","channel":"internal","commitSha":"$revision",
"notes":"Homefellow${label:+ ($label)}: the real app, mailbox $mailbox",
"platform":"ios","profileExpiresAt":"$expires","retentionDays":30,"version":"$version"}
JSON
status="$(curl -sS -o "$work/created.json" -w '%{http_code}' --max-time 60 -H @"$headers" \
  -H 'content-type: application/json' --data-binary @"$work/release.json" "$base_url/api/publisher/releases")"
[[ "$status" =~ ^2 ]] || { echo "Release creation failed ($status): $(plutil -extract error raw -o - "$work/created.json" 2>/dev/null)" >&2; exit 1; }
upload_url="$(plutil -extract uploadUrl raw -o - "$work/created.json")"
[[ "$upload_url" == "$base_url/"* ]] || { echo 'App Shelf returned an untrusted upload address.' >&2; exit 1; }
status="$(curl -sS -o "$work/published.json" -w '%{http_code}' --max-time 600 -X PUT -H @"$headers" \
  -H 'content-type: application/octet-stream' -H "x-artifact-sha256: $ipa_sha" \
  --data-binary @"$ipa" "$upload_url")"
rm -f "$headers"
[[ "$status" =~ ^2 ]] || { echo "Upload failed ($status): $(plutil -extract error raw -o - "$work/published.json" 2>/dev/null)" >&2; exit 1; }
[[ "$(plutil -extract status raw -o - "$work/published.json")" == ready ]] || { echo 'App Shelf did not say ready.' >&2; exit 1; }
install_url="$(plutil -extract installUrl raw -o - "$work/published.json")"
link_expires="$(plutil -extract expiresAt raw -o - "$work/published.json")"
[[ "$install_url" == "$base_url/i/aps_install_"* ]] || { echo 'App Shelf returned an untrusted install link.' >&2; exit 1; }

( umask 077; cat > "$out_dir/latest-install.md" <<MD
### Install Homefellow${label:+ ($label)}

[**Open App Shelf and install this build**]($install_url)

- Version: \`$version\`
- Build: \`$build_number\`
- Mailbox: $mailbox
- Source: \`${revision:0:12}\`
- IPA SHA-256: \`$ipa_sha\`
- Install link expires: $link_expires
- Provisioning profile expires: $expires
- Devices in the profile: $devices
MD
)
echo "Published build $build_number."
echo "Install link: $install_url"
echo "Install handoff: $out_dir/latest-install.md"
