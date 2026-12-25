#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/target}"
mkdir -p .build
if [[ -n "${WASI_SDK_PATH:-}" ]]; then
  export CC_wasm32_wasip1="$WASI_SDK_PATH/bin/clang"
  export AR_wasm32_wasip1="$WASI_SDK_PATH/bin/llvm-ar"
  sysroot="$WASI_SDK_PATH/share/wasi-sysroot"
else
  export CC_wasm32_wasip1="${CC_wasm32_wasip1:-clang}"
  export AR_wasm32_wasip1="${AR_wasm32_wasip1:-llvm-ar-18}"
  sysroot="${WASI_SYSROOT:-$PWD/.build/wasi/usr}"
  if [[ ! -d "$sysroot" && -z "${WASI_SYSROOT:-}" ]]; then
    (cd .build && apt-get download wasi-libc && dpkg-deb -x wasi-libc_*.deb wasi)
  fi
fi
export CFLAGS_wasm32_wasip1="--target=wasm32-wasi --sysroot=$sysroot -DSQLITE_TEMP_STORE=3 -DSQLITE_OMIT_LOAD_EXTENSION"
builder=../../scripts/build_paths.py
if [[ ${1:-} == check ]]; then
  exec python3 "$builder" cargo clippy --locked --release --lib --target wasm32-wasip1 -- -D warnings
fi
python3 "$builder" cargo build --locked --release --lib --target wasm32-wasip1
binary="$CARGO_TARGET_DIR/wasm32-wasip1/release/homefellow_browser.wasm"
python3 "$builder" check "$binary"
cp "$binary" .build/core.wasm
