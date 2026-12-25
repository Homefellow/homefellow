#!/usr/bin/env bash
# Build only the reviewed development writer. Never reuse the candidate's target.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $# == 1 ]] || { echo "Usage: scripts/previous-client.sh <new directory>" >&2; exit 2; }
rev=$(python3 -IB tools/harness/continuity.py baseline)
umask 077
mkdir -- "$1"
work=$(realpath -- "$1")
mkdir "$work/source"
git archive --format=tar "$rev" | tar -xf - -C "$work/source"
(
    cd "$work/source"
    CARGO_TARGET_DIR="$work/target" cargo build --locked -p homefellow-cli --features homefellow-ffi/ask-agent
    rustc -Vv > "$work/rustc"
    cargo -V >> "$work/rustc"
)
cli="$work/target/debug/homefellow-cli"
digest=$(sha256sum "$cli" | cut -d ' ' -f 1)
echo "Earlier development source $rev built CLI $digest"
printf '%s\n%s\n' "$rev" "$digest" > "$work/previous"
