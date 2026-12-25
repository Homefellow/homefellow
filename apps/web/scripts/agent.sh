#!/usr/bin/env bash
# The model adapter uses browser promises. It targets web JS, separately
# from the WASI filesystem and SQLite in core.wasm.
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/target}"
builder=../../scripts/build_paths.py
bindgen="${WASM_BINDGEN:-wasm-bindgen}"
if [[ "$("$bindgen" --version 2>/dev/null || true)" != 'wasm-bindgen 0.2.130' ]]; then
  echo 'Install wasm-bindgen-cli 0.2.130 or set WASM_BINDGEN to its wasm-bindgen binary.' >&2
  exit 1
fi
python3 "$builder" cargo build --manifest-path agent/Cargo.toml --locked --release --lib --target wasm32-unknown-unknown
"$bindgen" --target web --remove-name-section --remove-producers-section --out-dir .build/agent --out-name oi-kit \
  "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/homefellow_ask_web.wasm"
python3 "$builder" check .build/agent/oi-kit_bg.wasm
