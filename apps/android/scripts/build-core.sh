#!/bin/sh
# Builds the core for Android and its Kotlin bindings. Run from anywhere; Gradle runs it before every build
# (app/build.gradle.kts, the coreLibs task). Everything it makes stays out of Git:
#   target/app-android/                         Rust for each Android ABI, built without the file key store
#   apps/android/app/src/main/jniLibs/<abi>/    libhomefellow_ffi.so (and libc++_shared.so on 64-bit ABIs), stripped
#   apps/android/app/build/generated/uniffi/    the Kotlin bindings (package uniffi.homefellow_ffi)
#
# ABIs: arm64-v8a and armeabi-v7a (phones, tablets and picture frames), and x86_64 for the emulator on this
# machine. 64-bit ABIs (arm64-v8a, x86_64) enable Ask's full engine with on-device llama.cpp (`ask-local`, which
# also ships libc++_shared.so); 32-bit armeabi-v7a enables Ask's agent with rustls TLS for a home model over
# HTTP/HTTPS (`ask-agent`, without llama.cpp). HOMEFELLOW_ANDROID_ABIS narrows it ("x86_64" for a quick emulator
# build). Every ABI is built for API 23 (Android 6), the app's minSdk.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$here/../.." && pwd)
export PATH="$HOME/.cargo/bin:$PATH"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
ndk_version="${ANDROID_NDK_VERSION:-29.0.14206865}"
if [ -z "${ANDROID_NDK_HOME:-}" ]; then
    if [ -d "$ANDROID_HOME/ndk/$ndk_version" ]; then
        ANDROID_NDK_HOME="$ANDROID_HOME/ndk/$ndk_version"
    else
        ANDROID_NDK_HOME=$(ls -d "$ANDROID_HOME"/ndk/* 2>/dev/null | sort -V | tail -1)
    fi
fi
export ANDROID_NDK_HOME
# llama.cpp's build script (Ask's on-device model) looks for this name.
export ANDROID_NDK="$ANDROID_NDK_HOME"
# The NDK's strip and sysroot libraries: libhomefellow_ffi.so is built with its symbols, which the bindings
# generator reads (UniFFI's metadata), and stripped as it's copied into the app.
strip=$(ls "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-strip | head -1)
ndk_lib=$(ls -d "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/sysroot/usr/lib | head -1)
# Its own target folder by default, so the host's tests and this build never mix features; callers may override.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/app-android}"
# Small and quick to load: one codegen unit, LTO, optimised for size, no debug information. Measured: 6.7 MB
# for arm64 against 10.4 MB with the default release profile (docs/research/frame-devices.md, 4.3).
export CARGO_PROFILE_RELEASE_DEBUG=0
export CARGO_PROFILE_RELEASE_LTO=true
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
export CARGO_PROFILE_RELEASE_OPT_LEVEL=s

abis="${HOMEFELLOW_ANDROID_ABIS:-arm64-v8a armeabi-v7a x86_64}"
voice_local="${HOMEFELLOW_VOICE_LOCAL:-0}"
jni="$here/app/src/main/jniLibs"
gen="$here/app/build/generated/uniffi"
step() { printf '== %s\n' "$*"; }

triple() {
    case "$1" in
        arm64-v8a) echo aarch64-linux-android ;;
        armeabi-v7a) echo armv7-linux-androideabi ;;
        x86_64) echo x86_64-linux-android ;;
        x86) echo i686-linux-android ;;
        *) echo "unknown ABI $1" >&2; exit 1 ;;
    esac
}

ndk_triple() {
    case "$1" in
        arm64-v8a) echo aarch64-linux-android ;;
        armeabi-v7a) echo arm-linux-androideabi ;;
        x86_64) echo x86_64-linux-android ;;
        x86) echo i686-linux-android ;;
        *) echo "unknown ABI $1" >&2; exit 1 ;;
    esac
}

cd "$root"
first=""
for abi in $abis; do
    case "$abi" in
        arm64-v8a|x86_64)
            features="ask-local"
            needs_libcxx=1
            ;;
        armeabi-v7a|x86)
            features="ask-agent"
            needs_libcxx=0
            ;;
        *)
            echo "unknown ABI $abi" >&2
            exit 1
            ;;
    esac
    if [ "$voice_local" = "1" ]; then
        features="$features,voice-local"
        needs_libcxx=1
    fi
    step "rust for $abi ($features, without the file key store)"
    # `rustc --crate-type cdylib`: Android loads a shared library, and crates/ffi stays lib + staticlib for
    # every other build.
    python3 scripts/build_paths.py cargo ndk --platform 23 --target "$abi" rustc --locked --release -p homefellow-ffi --no-default-features \
        --features "$features" --lib --crate-type cdylib
    so="$CARGO_TARGET_DIR/$(triple "$abi")/release/libhomefellow_ffi.so"
    mkdir -p "$jni/$abi"
    # A failed check cannot replace a working library reused by -PskipCore.
    candidate=$(mktemp "$jni/$abi/.core.XXXXXX")
    trap 'rm -f "$candidate"' EXIT
    "$strip" --strip-all -o "$candidate" "$so"
    python3 scripts/build_paths.py check "$candidate"
    mv "$candidate" "$jni/$abi/libhomefellow_ffi.so"
    trap - EXIT
    if [ "$voice_local" = "1" ]; then
        # Bundle only the sherpa-onnx shared libraries needed by libhomefellow_ffi.so (omit unused JNI/C++ wrappers).
        sherpa_dir=$(find "$CARGO_TARGET_DIR/sherpa-onnx-prebuilt" -type d -path "*/jniLibs/$abi" 2>/dev/null | head -1 || true)
        if [ -n "$sherpa_dir" ] && [ -d "$sherpa_dir" ]; then
            for lib_name in libsherpa-onnx-c-api.so libonnxruntime.so; do
                if [ -f "$sherpa_dir/$lib_name" ]; then
                    "$strip" --strip-unneeded -o "$jni/$abi/$lib_name" "$sherpa_dir/$lib_name"
                fi
            done
        fi
        rm -f "$jni/$abi/libsherpa-onnx-cxx-api.so" "$jni/$abi/libsherpa-onnx-jni.so"
    else
        rm -f "$jni/$abi/libsherpa-onnx-c-api.so" "$jni/$abi/libonnxruntime.so" \
            "$jni/$abi/libsherpa-onnx-cxx-api.so" "$jni/$abi/libsherpa-onnx-jni.so"
    fi
    if [ "$needs_libcxx" -eq 1 ]; then
        "$strip" --strip-unneeded -o "$jni/$abi/libc++_shared.so" "$ndk_lib/$(ndk_triple "$abi")/libc++_shared.so"
    else
        rm -f "$jni/$abi/libc++_shared.so"
    fi
    [ -n "$first" ] || first="$so"
done

# The isolated ARMv7 worker contributes only its library. The application
# always uses the bindings generated from the ARM64 library.
if [ "${1:-}" = --library-only ]; then
    [ "$abis" = armeabi-v7a ] || { echo "Expected only the ARMv7 target" >&2; exit 64; }
    exit 0
fi

step "kotlin bindings"
rm -rf "$gen"
sh "$root/crates/ffi/generate-bindings.sh" --library "$first" --language kotlin --out-dir "$gen" \
    --no-format
if grep -rq "fun \`open\`(\`folder\`" "$gen"; then
    echo "the bindings hold open(folder), the file key store's way in: built with the wrong features" >&2
    exit 1
fi
step "sizes"
for abi in $abis; do
    for lib_name in libhomefellow_ffi.so libc++_shared.so libsherpa-onnx-c-api.so libonnxruntime.so; do
        if [ -f "$jni/$abi/$lib_name" ]; then
            printf '%s\t%s\t%s bytes\n' "$abi" "$lib_name" "$(wc -c < "$jni/$abi/$lib_name")"
        fi
    done
done
