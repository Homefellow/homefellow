#!/usr/bin/env bash
# Run from the root after apps/ios/build.sh. Each child owns its own
# simulator, mailbox processes, scripted model endpoint and result bundle.
set -euo pipefail
revision=${1:?expected revision}
out=${2:?expected receipt directory}
mkdir -p "$out"

run_profile() {
    local profile=$1
    shift
    exec python3 tools/harness/ask_cards.py python3 tools/harness/apple_tests.py "$profile" \
        --revision "$revision" --output "$out/$profile.json" "$@"
}

# The phone reuses the build just verified by the build step. The tablet
# gets a separate Xcode database, products and indexes for this invocation.
run_profile phone &
phone=$!
run_profile tablet --isolated-build &
tablet=$!
failed=0
wait "$phone" || failed=1
wait "$tablet" || failed=1
exit "$failed"
