#!/bin/sh
# The generator is a host tool. Always read metadata from this build's library.
set -eu
if [ "${GITHUB_EVENT_NAME:-}" = pull_request ] && [ "${GITHUB_ACTIONS:-}" = true ] &&
        [ "$CARGO_TARGET_DIR" = "${RUNNER_TEMP:-}/target" ] && [ -x "$CARGO_TARGET_DIR/ci-bindgen" ]; then
    exec "$CARGO_TARGET_DIR/ci-bindgen" generate "$@"
fi
cargo build --locked --release -p homefellow-ffi --features bindgen --bin uniffi-bindgen
exec "$CARGO_TARGET_DIR/release/uniffi-bindgen" generate "$@"
