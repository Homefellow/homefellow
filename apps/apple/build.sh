#!/bin/sh
# Build a local preview. Production keeps its existing build and distribution scripts.
set -eu
cd "$(dirname "$0")/../.."
# Keep the hosted runner's rustup proxies available after the usual build tools.
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/apple}"
exec python3 -IB apps/apple/channel.py build "$@"
