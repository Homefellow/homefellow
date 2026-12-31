#!/usr/bin/env bash
# Exercise the shared Swift package and portable iOS XCTest cases on Linux.
set -euo pipefail
cd "$(dirname "$0")/.."
scratch="$PWD/tools/harness/out/apple-linux"
mkdir -p "$scratch"

# Expose only the selected source files and keep them read-only. Both swift test
# invocations use checkout-local build directories and rerun their tests.
mounts=()
mount_source() {
    # A missing input must fail instead of Docker creating an empty directory.
    mounts+=(--mount "type=bind,src=$PWD/$1,dst=$2,readonly")
}
for file in Package.swift Sources Tests; do
    mount_source "apps/apple/$file" "/apple/$file"
done
mount_source assets/lists/models.json /models.json
mount_source crates/ffi/tests/fixtures/exchanges.json /exchanges.json
mount_source tools/harness/apple-linux/Package.swift /client/Package.swift
mount_source apps/apple/Sources/Values /client/Sources/Homefellow/Values
mount_source apps/ios/Core/Models /client/Sources/Homefellow/Models
for file in apps/apple/Sources/Maintenance/Maintenance.swift \
    apps/ios/Tests/NativeWireTests.swift \
    apps/ios/Core/Ask/{AskModels,AskCardDraft}.swift \
    apps/ios/Core/{ClientLimits,CoreError,CoreOperation,CoreRunner,Debouncer,Platform,RefusalCode,SyncSignals}.swift; do
    mount_source "$file" "/client/Sources/Homefellow/${file##*/}"
done
for file in apps/ios/Tests/{Dates,DateWheels,Debouncer}Tests.swift apps/ios/Screens/Ask/AskModelsCatalogTests.swift; do
    mount_source "$file" "/client/Tests/HomefellowTests/${file##*/}"
done

# Stream Swift sources without exposing the checkout or local Xcode build trees.
# Include new files and tolerate deletions in a developer's working tree.
git ls-files --cached --others --exclude-standard -z -- 'apps/ios/*.swift' |
    while IFS= read -r -d '' file; do
        if [[ -f "$file" && ! -L "$file" ]]; then printf '%s\0' "$file"; fi
    done |
    tar -cf - --null --no-recursion -T - |
    docker run -i --rm --pull=never --network=none --read-only --tmpfs /tmp:rw,exec \
    --cpus=4 --memory=6g \
    --user "$(id -u):$(id -g)" --cap-drop=ALL --security-opt=no-new-privileges \
    -e HOME=/scratch -v "$scratch:/scratch" "${mounts[@]}" swift:6.2-noble \
    bash -eo pipefail -c '
        # Parsing needs no Apple SDK. It cannot type-check framework references.
        tar -C /tmp -xf -
        find /tmp/apps/ios -name "*.swift" -print0 |
            xargs -0 swiftc -frontend -parse -target arm64-apple-ios18.0-simulator -swift-version 5 -DDEBUG
        common=(--jobs 4 --config-path /scratch/config --cache-path /scratch/cache --security-path /scratch/security)
        swift test "${common[@]}" --package-path /apple --scratch-path /scratch/apple
        client=("${common[@]}" --package-path /client --scratch-path /scratch/client)
        # Corelibs Foundation looks for Bundle.main resources next to the test binary.
        bin=$(swift build "${client[@]}" --show-bin-path)
        mkdir -p "$bin"
        ln -sfn /models.json "$bin/"
        swift test "${client[@]}" --disable-swift-testing
        "$bin/Homefellow" /exchanges.json
    '
