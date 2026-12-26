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
failed=0
if [[ ${RUNNER_ENVIRONMENT:-} == github-hosted ]]; then
    # Avoid two first boots and two UI suites competing on one hosted Mac.
    (run_profile phone) || failed=1
    (run_profile tablet --isolated-build) || failed=1
else
    run_profile phone &
    phone=$!
    run_profile tablet --isolated-build &
    tablet=$!
    wait "$phone" || failed=1
    wait "$tablet" || failed=1
fi
exit "$failed"
