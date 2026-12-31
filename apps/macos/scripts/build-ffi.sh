#!/bin/sh
# Builds homefellow-ffi for macOS without FileKeyStore, generates Swift UniFFI bindings,
# packages apps/macos/Generated/HomefellowFFI.xcframework, and refreshes apps/macos/Generated/Assets.xcassets.
#
#   apps/macos/scripts/build-ffi.sh [aarch64-apple-darwin|x86_64-apple-darwin]
set -eu

default_target() {
    case "$(uname -m)" in
        arm64|aarch64) echo "aarch64-apple-darwin" ;;
        x86_64) echo "x86_64-apple-darwin" ;;
        *) echo "aarch64-apple-darwin" ;;
    esac
}

target="${1:-$(default_target)}"
case "$target" in
    aarch64-apple-darwin|x86_64-apple-darwin) ;;
    *) echo "usage: apps/macos/scripts/build-ffi.sh [aarch64-apple-darwin|x86_64-apple-darwin]" >&2; exit 64 ;;
esac

app="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$app/../.." && pwd)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/app-macos}"
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-15.0}"
export CARGO_PROFILE_RELEASE_DEBUG=0

lib=libhomefellow_ffi.a
gen="$app/Generated"
step() { printf '== %s\n' "$*"; }

features="ask-local-apple"
if [ "${HOMEFELLOW_VOICE_LOCAL:-0}" = "1" ]; then
    features="$features,voice-local"
fi
step "rust for $target, without the file key store ($features)"
(cd "$root" && python3 scripts/build_paths.py cargo build --locked --release -p homefellow-ffi --no-default-features --features "$features" --lib --target "$target")
built_lib="$CARGO_TARGET_DIR/$target/release/$lib"

step "swift bindings"
mkdir -p "$gen"
work=$(mktemp -d "$gen/.ffi.XXXXXX")
trap 'rm -rf "$work"' EXIT
(cd "$root" && sh crates/ffi/generate-bindings.sh \
    --library "$built_lib" --language swift --out-dir "$work/bindings")
if grep -q "func open(folder" "$work/bindings/homefellow_ffi.swift"; then
    echo "the bindings hold open(folder:), the file key store's way in: built with the wrong features" >&2
    exit 1
fi

step "xcframework ($target)"
headers="$work/headers"
mkdir -p "$headers"
cp "$work/bindings/homefellow_ffiFFI.h" "$headers/"
cp "$work/bindings/homefellow_ffiFFI.modulemap" "$headers/module.modulemap"
xcodebuild -create-xcframework \
    -library "$built_lib" -headers "$headers" \
    -output "$work/HomefellowFFI.xcframework" >/dev/null

# Replacing an identical module map or header invalidates every Swift compile.
# Sync only these products, removing obsolete slices while preserving unchanged files.
rsync -rc --delete "$work/bindings" "$headers" "$work/HomefellowFFI.xcframework" \
    "$work/bindings/homefellow_ffi.swift" "$gen/"

step "asset catalog: macOS app icon"
sh "$app/scripts/assets.sh"
