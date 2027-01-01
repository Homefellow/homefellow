#!/usr/bin/env bash
# Real local client processes, disposable fictional data, loopback services.
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-quick}" in
    quick|extended) tier=${1:-quick} ;;
    first-release)
        [[ $# == 2 ]] || { echo "Expected a new receipt path" >&2; exit 2; }
        exec python3 -IB tools/harness/continuity.py first-release "$2"
        ;;
    historical)
        [[ $# == 2 ]] || { echo "Expected previous-client build directory" >&2; exit 2; }
        exec python3 -IB tools/harness/continuity.py historical "$2"
        ;;
    *) echo "Usage: scripts/test-household.sh [quick|extended|first-release <receipt>|historical <directory>]" >&2; exit 2 ;;
esac
[[ $# -le 1 ]] || exit 2
python3 -IB tools/harness/test_mixed.py
python3 -IB tools/harness/test_continuity.py
bin="${CARGO_TARGET_DIR:-target}/debug"
cli="$bin/homefellow-cli"
mailbox="$bin/homefellow-mailbox"
prior=()
extra=()
packages=(-p homefellow-cli -p homefellow-mailbox)
if [[ $tier == extended ]]; then
    packages+=(-p homefellow-node --features homefellow-ffi/ask-agent)
    extra+=(--ask --node "$bin/homefellow-node")
    if [[ -n ${HF_PREVIOUS_CLI:-} || -n ${HF_PREVIOUS_SHA256:-} ]]; then
        prior+=(--previous "${HF_PREVIOUS_CLI:?}" --previous-sha256 "${HF_PREVIOUS_SHA256:?}")
    fi
fi
cargo build --locked "${packages[@]}"
python3 -IB tools/harness/mixed.py "${prior[@]}"
python3 -IB tools/verification/scenarios/groceries.py -v
python3 -IB tools/harness/stars.py --candidate "$cli" --peer "$cli" --mailbox "$mailbox"
if [[ $tier == extended ]]; then
    python3 -IB tools/harness/mixed.py "${extra[@]}" "${prior[@]}"
    previous=${HF_PREVIOUS_CLI:-$cli}
    if [[ ${#prior[@]} == 0 ]]; then
        echo 'No historical binary provided. Checking same-build restart and recovery only.'
    else
        python3 -IB tools/harness/upgrade.py --previous "$previous" --candidate "$cli" --peer "$previous" --mailbox "$mailbox"
    fi
    python3 -IB tools/harness/upgrade.py --previous "$previous" --candidate "$cli" --peer "$cli" --mailbox "$mailbox"
    python3 -IB tools/harness/recovery.py --previous "$previous" --candidate "$cli" --mailbox "$mailbox"
fi
