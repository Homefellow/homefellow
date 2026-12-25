#!/usr/bin/env bash
# Builds, inspects, and (when signing env vars are set) signs the Android Release APK (and optional AAB),
# mirroring apps/ios/scripts/release-mac.sh's release discipline.
#
#   apps/android/release-app.sh [options]
#
# Signing (optional — omit for unsigned verification builds; never store secrets in Git):
#   HF_ANDROID_KEYSTORE           Path to release keystore (.jks / .keystore)
#   HF_ANDROID_KEYSTORE_PASSWORD  Keystore password
#   HF_ANDROID_KEY_ALIAS          Key alias inside keystore
#   HF_ANDROID_KEY_PASSWORD       Key password (defaults to HF_ANDROID_KEYSTORE_PASSWORD)
#
# Versioning:
#   HF_VERSION_CODE               Positive integer <= 2100000000 (default: UTC YYYYMMDDHH)
#   HF_VERSION_NAME               Semantic version (default: root VERSION)
set -euo pipefail

usage() {
    cat <<'EOF'
Usage: apps/android/release-app.sh [options]

Options:
  --dry-run             Validate git state, inputs, and tools; print build steps without building.
  --version-code <N>    Set Android versionCode (positive int <= 2100000000; default: UTC YYYYMMDDHH).
  --version-name <V>    Override Android versionName (default: root VERSION).
  --skip-core           Skip apps/android/scripts/build-core.sh and pass -PskipCore to Gradle.
  --bundle              Also build Play Store App Bundle (:app:bundleRelease -> .aab).
  --allow-dirty         Allow building from a working tree with uncommitted changes.
  -h, --help            Show this help.
EOF
}

# This wrapper writes the public download filename. Nightly uses Gradle directly.
case "${HF_CHANNEL-production}" in
    production) ;;
    *) echo "release-app.sh is for production only" >&2; exit 64 ;;
esac

dry_run=0
skip_core=0
build_bundle=0
allow_dirty=0
version_code="${HF_VERSION_CODE:-}"
version_name="${HF_VERSION_NAME:-}"

while [ "$#" -gt 0 ]; do
    case "$1" in
        --dry-run) dry_run=1; shift ;;
        --skip-core) skip_core=1; shift ;;
        --bundle) build_bundle=1; shift ;;
        --allow-dirty) allow_dirty=1; shift ;;
        --version-code) version_code="${2:?missing value for --version-code}"; shift 2 ;;
        --version-name) version_name="${2:?missing value for --version-name}"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "unknown option: $1" >&2; usage >&2; exit 64 ;;
    esac
done

app_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$app_dir/../.." && pwd)"
out_dir="$app_dir/out/release"

export PATH="$HOME/.cargo/bin:$PATH"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
[ -d "$ANDROID_HOME" ] || { echo "ANDROID_HOME not found: $ANDROID_HOME" >&2; exit 1; }

if [ -z "$version_name" ]; then
    version_name="$(tr -d ' \r\n' < "$root/VERSION")"
fi
if [ -z "$version_code" ]; then
    version_code="$(date -u +%Y%m%d%H)"
fi

if ! printf '%s\n' "$version_code" | grep -Eq '^[0-9]+$' || [ "$version_code" -lt 1 ] || [ "$version_code" -gt 2100000000 ]; then
    echo "versionCode must be an integer between 1 and 2100000000, got: $version_code" >&2
    exit 64
fi
if ! printf '%s\n' "$version_name" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$'; then
    echo "versionName must be SemVer, got: $version_name" >&2
    exit 64
fi

if [ "$allow_dirty" -eq 0 ]; then
    if [ -n "$(git -C "$root" status --porcelain -- apps/android assets crates vendor Cargo.toml Cargo.lock VERSION)" ]; then
        echo "working tree has uncommitted changes; commit first or pass --allow-dirty" >&2
        exit 1
    fi
fi

revision="$(git -C "$root" rev-parse HEAD)"
short_rev="${revision:0:8}"

signed=0
if [ -n "${HF_ANDROID_KEYSTORE:-}" ]; then
    signed=1
    [ -f "$HF_ANDROID_KEYSTORE" ] || { echo "keystore file not found: $HF_ANDROID_KEYSTORE" >&2; exit 1; }
    mode_bits="$(stat -c '%a' "$HF_ANDROID_KEYSTORE" 2>/dev/null || stat -f '%Lp' "$HF_ANDROID_KEYSTORE")"
    if (( 8#$mode_bits & 077 )); then
        echo "keystore has unsafe permissions ($mode_bits); run chmod 600 $HF_ANDROID_KEYSTORE" >&2
        exit 1
    fi
    [ -n "${HF_ANDROID_KEYSTORE_PASSWORD:-}" ] || { echo "HF_ANDROID_KEYSTORE_PASSWORD must be set" >&2; exit 64; }
    [ -n "${HF_ANDROID_KEY_ALIAS:-}" ] || { echo "HF_ANDROID_KEY_ALIAS must be set" >&2; exit 64; }
fi

find_build_tool() {
    local tool="$1"
    if [ -d "$ANDROID_HOME/build-tools" ]; then
        find "$ANDROID_HOME/build-tools" -maxdepth 2 -type f -name "$tool" 2>/dev/null | sort -V | tail -1 || true
    fi
}

apksigner_bin="$(find_build_tool apksigner)"

if [ "$signed" -eq 1 ] && [ -z "$apksigner_bin" ]; then
    echo "apksigner not found under $ANDROID_HOME/build-tools (required to verify signed release APK)" >&2
    exit 1
fi

download_name="homefellow-${version_name}.apk"
echo "==> Homefellow Android release plan"
echo "  version:      $version_name ($version_code)"
echo "  revision:     $revision"
echo "  abis:         arm64-v8a (ask-local), armeabi-v7a (ask-agent)"
echo "  signing:      $([ "$signed" -eq 1 ] && echo "enabled (HF_ANDROID_KEYSTORE)" || echo "unsigned (HF_ANDROID_KEYSTORE not set)")"
echo "  artifacts:    APK$(if [ "$build_bundle" -eq 1 ]; then echo " + AAB"; fi)"
echo "  skip-core:    $([ "$skip_core" -eq 1 ] && echo "yes" || echo "no")"
echo "  output dir:   $out_dir"
if [ "$signed" -eq 1 ]; then
    echo "  download:     $version_name/$download_name"
fi

if [ "$dry_run" -eq 1 ]; then
    echo "[dry-run] would run:"
    if [ "$skip_core" -eq 0 ]; then
        echo "  HOMEFELLOW_ANDROID_ABIS='arm64-v8a armeabi-v7a' $app_dir/scripts/build-core.sh"
    fi
    gradle_preview="./gradlew :app:testDebugUnitTest :app:assembleRelease"
    if [ "${HF_CHANNEL:-}" = production ]; then
        echo "  (cd $app_dir && unset HF_CHANNEL && ./gradlew :app:testDebugUnitTest -PskipCore)"
        gradle_preview="./gradlew :app:assembleRelease"
    fi
    [ "$build_bundle" -eq 1 ] && gradle_preview="$gradle_preview :app:bundleRelease"
    [ "$skip_core" -eq 1 ] && gradle_preview="$gradle_preview -PskipCore"
    echo "  (cd $app_dir && $gradle_preview -PHF_VERSION_CODE=$version_code -PHF_VERSION_NAME=$version_name)"
    echo "  inspect Release APK (ABIs, merged manifest, BuildConfig, apksigner)"
    echo "  write artifacts & SHA256SUMS.txt to $out_dir"
    exit 0
fi

if [ "$skip_core" -eq 0 ]; then
    echo "==> building 2-ABI release native libraries (arm64-v8a, armeabi-v7a)"
    HOMEFELLOW_ANDROID_ABIS="arm64-v8a armeabi-v7a" "$app_dir/scripts/build-core.sh"
fi

gradle_tasks=(:app:testDebugUnitTest :app:assembleRelease)
if [ "${HF_CHANNEL:-}" = production ]; then
    # Explicit production only enables Release. Run the usual JVM tests in
    # a separate invocation using the already generated Kotlin bindings.
    (cd "$app_dir" && unset HF_CHANNEL && ./gradlew :app:testDebugUnitTest -PskipCore)
    gradle_tasks=(:app:assembleRelease)
fi
if [ "$build_bundle" -eq 1 ]; then
    gradle_tasks+=(:app:bundleRelease)
fi
gradle_args=(
    "-PHF_VERSION_CODE=$version_code"
    "-PHF_VERSION_NAME=$version_name"
)
if [ "$skip_core" -eq 1 ]; then
    gradle_args+=("-PskipCore")
fi

echo "==> running Gradle: ${gradle_tasks[*]}"
(cd "$app_dir" && ./gradlew "${gradle_tasks[@]}" "${gradle_args[@]}")

apk_dir="$app_dir/app/build/outputs/apk/release"
if [ "$signed" -eq 1 ]; then
    built_apk="$apk_dir/app-release.apk"
else
    built_apk="$apk_dir/app-release-unsigned.apk"
fi
[ -f "$built_apk" ] || { echo "expected Release APK not found in $apk_dir" >&2; exit 1; }

verify=(--version-name "$version_name" --version-code "$version_code")
if [ "${HF_CHANNEL:-}" = production ]; then verify+=(--channel production); fi
if [ "$signed" -eq 1 ]; then verify+=(--signed); fi
"$app_dir/scripts/verify-apk.sh" "${verify[@]}" "$built_apk"

mkdir -p "$out_dir"
suffix="$( [ "$signed" -eq 1 ] && echo "" || echo "-unsigned" )"
apk_dest="$out_dir/Homefellow-${version_name}-${version_code}-${short_rev}${suffix}.apk"
cp "$built_apk" "$apk_dest"

published=("$(basename "$apk_dest")")
if [ "$signed" -eq 1 ]; then
    # /download/android checks this exact filename in the version directory.
    cp "$apk_dest" "$out_dir/$download_name"
    published+=("$download_name")
fi
if [ "$build_bundle" -eq 1 ]; then
    built_aab="$app_dir/app/build/outputs/bundle/release/app-release.aab"
    [ -f "$built_aab" ] || { echo "expected Release AAB not found: $built_aab" >&2; exit 1; }
    aab_dest="$out_dir/Homefellow-${version_name}-${version_code}-${short_rev}${suffix}.aab"
    cp "$built_aab" "$aab_dest"
    published+=("$(basename "$aab_dest")")
fi

(
    cd "$out_dir"
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "${published[@]}" > SHA256SUMS.txt
    else
        shasum -a 256 "${published[@]}" > SHA256SUMS.txt
    fi
)

echo "==> release artifacts written to $out_dir"
cat "$out_dir/SHA256SUMS.txt"
