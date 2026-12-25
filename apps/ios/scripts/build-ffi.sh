#!/bin/sh
# Builds homefellow-ffi for an iOS Rust target without FileKeyStore, generates Swift UniFFI bindings,
# packages apps/ios/Generated/HomefellowFFI.xcframework, and refreshes apps/ios/Generated/Assets.xcassets.
# Shared by apps/ios/build.sh (aarch64-apple-ios-sim) and apps/ios/scripts/release-mac.sh (aarch64-apple-ios).
#
#   apps/ios/scripts/build-ffi.sh <aarch64-apple-ios-sim|aarch64-apple-ios>
set -eu

target="${1:-}"
case "$target" in
    aarch64-apple-ios-sim|aarch64-apple-ios) ;;
    *) echo "usage: apps/ios/scripts/build-ffi.sh <aarch64-apple-ios-sim|aarch64-apple-ios>" >&2; exit 64 ;;
esac

app="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$app/../.." && pwd)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/app-ios}"
export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-18.0}"
export CARGO_PROFILE_RELEASE_DEBUG=0

lib=libhomefellow_ffi.a
gen="$app/Generated"
mkdir -p "$gen"
step() { printf '== %s\n' "$*"; }

voice_local="${HOMEFELLOW_VOICE_LOCAL:-0}"
if [ "$voice_local" = "1" ]; then
    step "rust for $target, without the file key store (with local sherpa-onnx voice)"
    (cd "$root" && python3 scripts/build_paths.py cargo build --locked --release -p homefellow-ffi --no-default-features --features voice-local --lib --target "$target")
else
    step "rust for $target, without the file key store"
    (cd "$root" && python3 scripts/build_paths.py cargo build --locked --release -p homefellow-ffi --no-default-features --lib --target "$target")
fi
built_lib="$CARGO_TARGET_DIR/$target/release/$lib"

if [ "$voice_local" = "1" ]; then
    sherpa_xcf=$(find "$CARGO_TARGET_DIR/sherpa-onnx-prebuilt" -maxdepth 3 -type d -name "*.xcframework" 2>/dev/null | head -1 || true)
    if [ -n "$sherpa_xcf" ] && [ -d "$sherpa_xcf" ]; then
        xcf_name=$(basename "$sherpa_xcf")
        rm -rf "${gen:?}/${xcf_name:?}"
        cp -R "$sherpa_xcf" "$gen/"
        cat > "$gen/voice.yml" <<EOF
targetTemplates:
  VoiceLocalDeps:
    dependencies:
      - framework: Generated/$xcf_name
        embed: true
        codeSign: true
EOF
    else
        echo "error: HOMEFELLOW_VOICE_LOCAL=1 but no sherpa-onnx xcframework found in $CARGO_TARGET_DIR/sherpa-onnx-prebuilt" >&2
        exit 1
    fi
else
    rm -rf "$gen/SherpaOnnxC.xcframework"
    cat > "$gen/voice.yml" <<'EOF'
targetTemplates:
  VoiceLocalDeps: {}
EOF
fi

step "swift bindings"
(cd "$root" && cargo build --locked --release -p homefellow-ffi --features bindgen --bin uniffi-bindgen)
rm -rf "$gen/bindings"
(cd "$root" && "$CARGO_TARGET_DIR/release/uniffi-bindgen" generate \
    --library "$built_lib" --language swift --out-dir "$gen/bindings")
if grep -q "func open(folder" "$gen/bindings/homefellow_ffi.swift"; then
    echo "the bindings hold open(folder:), the file key store's way in: built with the wrong features" >&2
    exit 1
fi

step "xcframework ($target)"
headers="$gen/headers"
rm -rf "$headers" "$gen/HomefellowFFI.xcframework"
mkdir -p "$headers"
cp "$gen/bindings/homefellow_ffiFFI.h" "$headers/"
cp "$gen/bindings/homefellow_ffiFFI.modulemap" "$headers/module.modulemap"
xcodebuild -create-xcframework \
    -library "$built_lib" -headers "$headers" \
    -output "$gen/HomefellowFFI.xcframework" >/dev/null
cp "$gen/bindings/homefellow_ffi.swift" "$gen/homefellow_ffi.swift"

step "asset catalog: the lit house on night blue, as the icon and the launch image"
sh "$app/scripts/assets.sh"
