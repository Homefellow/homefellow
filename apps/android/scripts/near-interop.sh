#!/usr/bin/env bash
# End-to-end cross-platform reverse joining over iroh (with https://relay.homefellow.org fallback):
# 1. A fresh mailbox runs on this Linux machine, reachable from both the iPhone simulator on the Mac
#    and the Android tablet emulator here.
# 2. The real iPhone app (on its simulator on the Mac) sets up the Riveras.
# 3. The Android tablet emulator opens fresh and shows its `hfnear2:` QR code over iroh.
# 4. The real iPhone app opens Settings -> Devices -> Add a device side by side, takes the Android's
#    `hfnear2:` code, chooses "The household's, shared", and admits it — transferring the sealed
#    household copy directly over iroh (with relay.homefellow.org fallback).
# 5. The Android tablet loads the household and automatically switches into the shared Family Screen.
#
#   apps/android/scripts/near-interop.sh
#   apps/android/scripts/near-interop.sh --loopback-mailbox
#
# The second form requires HOMEFELLOW_MAILBOX to name a disposable loopback
# mailbox already forwarded to the same port on both test devices.
# Set HOMEFELLOW_TEST_RELAY to use a private loopback relay on both devices.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$here/../.." && pwd)
host="${HOMEFELLOW_IOS_HOST:-}"
[ -n "$host" ] || { echo "set HOMEFELLOW_IOS_HOST to the SSH host of your build Mac" >&2; exit 64; }
dir="${HOMEFELLOW_IOS_DIR:-Development/homefellow-app-near}"
sim="${HOMEFELLOW_APP_SIM:-HF-App}"
adb="${ADB:-$HOME/Android/Sdk/platform-tools/adb}"
cmd="$here/scripts/cmd.sh"
out="$here/out/near-interop"
bundle=org.homefellow.app
app="$dir/apps/ios/build/Build/Products/Debug-iphonesimulator/Homefellow.app"
apk="$here/app/build/outputs/apk/debug/app-debug.apk"

mkdir -p "$out"
export PATH="$HOME/.cargo/bin:$PATH"

step() { printf '== %s\n' "$*"; }
mac() { ssh -o BatchMode=yes "$host" "$@"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
json() { python3 -c "import json,sys; d=json.load(sys.stdin); print(eval(sys.argv[1]))" "$1"; }

relay_args=()
if [[ $# == 1 && $1 == --loopback-mailbox ]]; then
    mailbox="${HOMEFELLOW_MAILBOX:-}"
    [[ $mailbox =~ ^http://(127[.]0[.]0[.]1|localhost):[0-9]+$ ]] ||
        fail "set HOMEFELLOW_MAILBOX to the forwarded loopback test mailbox"
    if [[ -n ${HOMEFELLOW_TEST_RELAY:-} ]]; then
        [[ $HOMEFELLOW_TEST_RELAY =~ ^http://(127[.]0[.]0[.]1|localhost):[0-9]+$ ]] ||
            fail "set HOMEFELLOW_TEST_RELAY to the forwarded loopback test relay"
        relay_args=(--es near_relay "$HOMEFELLOW_TEST_RELAY")
    fi
elif [[ $# == 0 && -z ${HOMEFELLOW_TEST_RELAY:-} ]]; then
    addr="${HOMEFELLOW_HARNESS_ADDR:-$(tailscale ip -4 2>/dev/null | head -n1 || true)}"
    [ -n "$addr" ] || { echo "set HOMEFELLOW_HARNESS_ADDR to this machine's IP as the simulator reaches it" >&2; exit 64; }
    step "start a fresh local mailbox reachable by both Mac and Android emulator"
    (cd "$root" && CARGO_PROFILE_RELEASE_DEBUG=0 cargo build --quiet --locked --release -p homefellow-mailbox)
    target=$(cd "$root" && cargo metadata --locked --no-deps --format-version=1 | json 'd["target_directory"]')
    tmp=$(mktemp -d /tmp/hf-near-interop-XXXXXX)
    port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("0.0.0.0",0)); print(s.getsockname()[1])')
    "$target/release/homefellow-mailbox" "0.0.0.0:$port" "$tmp/mailbox.sqlite" >"$tmp/mailbox.log" 2>&1 &
    pid=$!
    trap 'kill $pid 2>/dev/null || true; rm -rf "$tmp"' EXIT INT TERM HUP
    mailbox="http://$addr:$port"
    sleep 1
else
    fail "usage: near-interop.sh [--loopback-mailbox]"
fi

export HOMEFELLOW_IOS_DIR="$dir" HOMEFELLOW_APP_SIM="$sim"
python3 "$root/tools/harness/app.py" up >/dev/null
udid=$(mac "xcrun simctl list devices -j" | python3 -c "
import json,sys
d=[x for r in json.load(sys.stdin)['devices'].values() for x in r if x['name']=='$sim']
assert len(d)==1, d; print(d[0]['udid'])")

step "build the iOS UI driver"
rsync -a --delete "$here/interop/ios-driver/" "$host:$dir/apps/android/interop/ios-driver/"
mac "cd $dir/apps/android/interop/ios-driver && /opt/homebrew/bin/xcodegen generate -q && xcodebuild build-for-testing -project HFDriver.xcodeproj -scheme HFDriver -destination 'platform=iOS Simulator,id=$udid' -derivedDataPath build -quiet" >/dev/null

step "iPhone: fresh install and seed the Riveras at $mailbox"
mac "xcrun simctl terminate $udid $bundle 2>/dev/null || true; xcrun simctl uninstall $udid $bundle 2>/dev/null || true; xcrun simctl install $udid $app"
mac "xcrun simctl launch $udid $bundle -HFSeedMailbox $mailbox -HFPlace today" >/dev/null
container=$(mac "xcrun simctl get_app_container $udid $bundle data")
i=0
until mac "test -f '$container/Library/Application Support/seeded'"; do
    i=$((i + 1))
    [ $i -lt 120 ] || fail "the Riveras weren't seeded on iPhone"
    sleep 1
done

step "Android tablet: fresh install and start listening with an hfnear2: QR code over iroh"
"$adb" uninstall "$bundle" >/dev/null 2>&1 || true
"$adb" install "$apk" >/dev/null
"$adb" shell am start -W -n "$bundle/.MainActivity" --ez near_join true "${relay_args[@]}" >/dev/null
code=""
for _ in $(seq 1 30); do
    code=$("$adb" shell run-as "$bundle" cat files/near-code.txt 2>/dev/null || true)
    [ -n "$code" ] && break
    sleep 1
done
[ -n "$code" ] || fail "Android never wrote its hfnear2: code"
echo "Android is ready to join"
sleep 1
"$adb" exec-out screencap -p > "$out/android-qr.png"

step "iPhone: admit the Android tablet as 'The household's, shared' over iroh"
out_driver=$(mac "cd $dir/apps/android/interop/ios-driver && env TEST_RUNNER_HF_CODE='$code' xcodebuild test-without-building -project HFDriver.xcodeproj -scheme HFDriver -destination 'platform=iOS Simulator,id=$udid' -derivedDataPath build -only-testing:HFDriver/Driver/testAdmitNearShared 2>&1 | grep -E 'error:|Test Case |TEST (EXECUTE )?(SUCCEEDED|FAILED)|\.xcresult$' | tail -25")
echo "$out_driver" | grep -q "TEST EXECUTE SUCCEEDED\|TEST SUCCEEDED" || { echo "$out_driver"; fail "iPhone testAdmitNearShared failed"; }
mac "cd '$dir' && sh -s -- '$udid'" <"$here/scripts/simulator-shot.sh" >"$out/iphone-admitted.png"

step "Android tablet: verify it joined as shared and holds the Riveras"
for _ in $(seq 1 20); do
    st=$("$cmd" '{"do":"status"}')
    if echo "$st" | json 'd.get("state") == "member"' | grep -q True; then break; fi
    sleep 1
done
echo "Android status: $("$cmd" '{"do":"status"}' | json '(d.get("state"), d.get("role"), d.get("family_screen"))')"
"$cmd" '{"do":"status"}' | json 'd.get("state") == "member" and d.get("role") == "shared"' | grep -q True || fail "Android did not join as shared"
"$cmd" '{"do":"sync"}' >/dev/null
people=$("$cmd" '{"do":"home_lists"}' | json '[p["name"] for p in d["lists"]["people"]]')
echo "Android people: $people"
"$cmd" '{"do":"home_lists"}' | json 'sorted(p["name"] for p in d["lists"]["people"]) == ["Eli", "Jo", "Nora", "Sam"]' | grep -q True ||
    fail "the shared copy did not contain the Riveras"
sleep 3
"$adb" exec-out screencap -p > "$out/android-family-screen.png"
echo "PASS: iPhone admitted Android tablet in reverse over iroh (screenshots in $out)"
