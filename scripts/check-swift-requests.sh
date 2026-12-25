#!/bin/bash
# Compile the app's real senders and decoders without opening a household or building an app.
set -euo pipefail
cd "$(dirname "$0")/.."
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
swiftc -swift-version 6 -whole-module-optimization -D CLIENT_EXCHANGES \
    apps/apple/Sources/Values/*.swift apps/apple/Sources/Maintenance/Maintenance.swift \
    apps/ios/Core/{ClientLimits,CoreError,CoreOperation,CoreRunner,Platform,RefusalCode,SyncSignals}.swift \
    apps/ios/Core/Models/*.swift apps/ios/Tests/NativeWireTests.swift -o "$scratch/check"
"$scratch/check" crates/ffi/tests/fixtures/exchanges.json
