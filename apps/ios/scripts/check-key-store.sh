#!/bin/sh
# The app executable can be a stub with the code in a debug dylib beside it.
set -eu
bin=${1:?Expected the app bundle}
if find "$bin" -type f -exec grep -l "FileKeyStore" {} + | grep -q .; then
    echo "the app holds the file key store" >&2
    exit 1
fi
# A hosted XCTest bundle can also mention KeychainStore. Only the app counts.
if ! find "$bin" \( -path "$bin/PlugIns" -o -path "$bin/Contents/PlugIns" \) -prune \
    -o -type f -exec grep -l "KeychainStore" {} + | grep -q .; then
    echo "the app lacks the Keychain store" >&2
    exit 1
fi
echo "checked: the file key store is not in the app"
