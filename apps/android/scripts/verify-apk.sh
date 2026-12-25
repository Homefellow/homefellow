#!/usr/bin/env bash
# Default to production even if the build shell exported a different HF_CHANNEL.
# Verifies:
#   1. Native ABIs: arm64-v8a (libhomefellow_ffi.so + libc++_shared.so) and armeabi-v7a only; zero x86/x86_64
#   2. 16 KB page-size compatibility: every arm64-v8a .so stored uncompressed with ELF PT_LOAD p_align >= 16384
#   3. Zero staging mailbox URLs in .dex bytecode
#   4. Packaged BuildConfig, endpoints, invite schemes, label and provider authorities
#   5. Packaged application ID, version, backup and debug flags, and absence of DebugCommands
#   6. Shared runtime catalogs, art, fonts and notices against the checked-in inputs
#   7. Optional signature verification via apksigner when --signed is passed
#
#   apps/android/scripts/verify-apk.sh [--channel development|staging|production] [--signed] [--version-name VERSION] [--version-code CODE] <apk>
set -euo pipefail

channel_args=()
signed=0
version_name=""
version_code=""
apk_path=""
while [ "$#" -gt 0 ]; do
    case "$1" in
        --channel) channel_args=(--channel "${2:?missing channel}"); shift 2 ;;
        --signed) signed=1; shift ;;
        --version-name) version_name="${2:?missing version name}"; shift 2 ;;
        --version-code) version_code="${2:?missing version code}"; shift 2 ;;
        -h|--help)
            echo "Usage: apps/android/scripts/verify-apk.sh [--channel development|staging|production] [--signed] [--version-name VERSION] [--version-code CODE] <apk>"
            exit 0
            ;;
        -*) echo "unknown option: $1" >&2; exit 64 ;;
        *)
            if [ -n "$apk_path" ]; then
                echo "expected a single APK path" >&2
                exit 64
            fi
            apk_path="$1"
            shift
            ;;
    esac
done

[ -n "$apk_path" ] || { echo "missing APK path" >&2; exit 64; }
[ -f "$apk_path" ] || { echo "APK not found: $apk_path" >&2; exit 1; }

app_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
android_home="${ANDROID_HOME:-$HOME/Android/Sdk}"

find_build_tool() {
    local tool="$1"
    if [ -d "$android_home/build-tools" ]; then
        find "$android_home/build-tools" -maxdepth 2 -type f -name "$tool" 2>/dev/null | sort -V | tail -1 || true
    fi
}

aapt2_bin="$(find_build_tool aapt2)"
apksigner_bin="$(find_build_tool apksigner)"

echo "==> inspecting built APK: $apk_path"
python3 -IB "$app_dir/scripts/verify-assets.py" "$apk_path"
[ -x "$aapt2_bin" ] || { echo "aapt2 is required to inspect the actual APK" >&2; exit 1; }
zipalign_bin="$(find_build_tool zipalign)"
[ -x "$zipalign_bin" ] || { echo "zipalign is required to check the APK layout" >&2; exit 1; }
"$zipalign_bin" -c -P 16 4 "$apk_path"
version_args=("${version_name:-$(cat "$app_dir/../../VERSION")}")
if [ -n "$version_code" ]; then version_args+=("$version_code"); fi
python3 -IB "$app_dir/scripts/verify-release.py" "$apk_path" "$aapt2_bin" "${version_args[@]}" "${channel_args[@]}"

if [ "$signed" -eq 1 ]; then
    [ -n "$apksigner_bin" ] || { echo "apksigner not found under $android_home/build-tools" >&2; exit 1; }
    echo "==> verifying APK signature with apksigner"
    "$apksigner_bin" verify --verbose "$apk_path"
fi
