#!/bin/sh
# The Kotlin side's tests on the emulator or device adb sees (app/src/androidTest), with local mailboxes.
# Each gets its own temporary database and process, stopped when the run ends. The emulator reaches this machine's loopback as 10.0.2.2.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$here/../.." && pwd)
export PATH="$HOME/.cargo/bin:$PATH"
(cd "$root" && CARGO_PROFILE_RELEASE_DEBUG=0 cargo build --quiet --release -p homefellow-mailbox)
target=${CARGO_TARGET_DIR:-target}
case "$target" in
    /*) ;;
    *) target="$root/$target" ;;
esac
tmp=$(mktemp -d /tmp/hf-android-mailbox-XXXXXX)
pids=""
stop_test_mailboxes() {
    for pid in $pids; do
        kill "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    done
    rm -rf "$tmp"
}
trap stop_test_mailboxes EXIT
trap 'exit 1' INT TERM HUP

# Keep the two sets of households within normal admission limits. Let the
# listener own its port from allocation and await startup before testing.
for name in mailbox editorMailbox; do
    log="$tmp/$name.log"
    "$target/release/homefellow-mailbox" 127.0.0.1:0 "$tmp/$name.sqlite" >"$log" 2>&1 &
    pid=$!
    pids="$pids $pid"
    attempts=0
    while ! grep -q '^mailbox listening on 127\.0\.0\.1:[0-9][0-9]*$' "$log"; do
        if ! kill -0 "$pid" 2>/dev/null || [ "$attempts" -ge 100 ]; then
            echo "Failed to start $name" >&2
            cat "$log" >&2
            exit 1
        fi
        sleep 0.05
        attempts=$((attempts + 1))
    done
    port=$(sed -n 's/^mailbox listening on 127\.0\.0\.1://p' "$log")
    set -- "$@" "-Pandroid.testInstrumentationRunnerArguments.$name=http://10.0.2.2:$port"
done
cd "$here"
python3 "$root/tools/harness/ask_cards.py" --emulator ./gradlew --console=plain "$@" :app:connectedDebugAndroidTest
