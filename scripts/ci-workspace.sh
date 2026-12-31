#!/usr/bin/env bash
# The 300-seed mailbox history took about as much CPU time as the other
# three histories combined. Keep the same workspace features on each runner.
set -euo pipefail
ordinary=(
    review_q1::p10_any_interleaving_ends_equal_and_nobody_waits_for_ever
    review_q2::p_plain_any_interleaving_ends_equal
    review_q2::p_members_with_removals_joins_side_by_side_and_recoveries
)
mailbox=review_q2::p_a_misbehaving_mailbox_ends_equal_and_nobody_waits
tests=(cargo test --locked --workspace --features homefellow-ffi/ask-agent)
case "$1" in
    workspace)
        skip=()
        for name in "${ordinary[@]}" "$mailbox"; do skip+=(--skip "$name"); done
        exec "${tests[@]}" -- --exact "${skip[@]}"
        ;;
    ordinary) cases=("${ordinary[@]}") ;;
    mailbox) cases=("$mailbox") ;;
    *) exit 64 ;;
esac
mkdir "${HF_HISTORY_RECEIPTS:?}"
# Three ordinary tests run concurrently. The mailbox worker has just one
# test, so use four threads for PRs and main. Keep release evidence in pairs.
parts=2
if [[ $1 == mailbox && ( ${GITHUB_EVENT_NAME:-} == pull_request ||
    ( ${GITHUB_EVENT_NAME:-} == push && ${GITHUB_REF:-} == refs/heads/main ) ) ]]; then
    parts=4
fi
HF_HISTORY_PARTS=$parts "${tests[@]}" --test all -- --exact "${cases[@]}"
