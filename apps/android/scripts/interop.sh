#!/bin/sh
# The Android app and the iOS app in one household, through a test mailbox: the iPhone (on its own simulator on
# a Mac) sets the Riveras up, invites; the Android emulator joins, shows the people and today's events, adds a
# to-do that the iPhone then shows, and shows a to-do the iPhone added. Then the other way round: the Android
# starts a household and the iPhone joins it by the invite's link.
#
#   apps/android/scripts/interop.sh [join|start|both]     (both)
#
# Needs: the iPhone app built (HOMEFELLOW_IOS_DIR=... python3 tools/harness/app.py build), the Android debug app
# installed on the emulator adb sees, and ssh to the build Mac. Screenshots land in apps/android/out/interop/.
#
#   HOMEFELLOW_IOS_HOST   SSH host for the build Mac (required)
#   HOMEFELLOW_IOS_DIR    build folder on the Mac (Development/homefellow-app-build-android)
#   HOMEFELLOW_APP_SIM    the iPhone simulator (HF-Droid), made by tools/harness/app.py up
#   HOMEFELLOW_MAILBOX    test mailbox URL (required; never use the production mailbox)
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
root=$(cd "$here/../.." && pwd)
host="${HOMEFELLOW_IOS_HOST:-}"
[ -n "$host" ] || { echo "set HOMEFELLOW_IOS_HOST to the SSH host of your build Mac" >&2; exit 64; }
dir="${HOMEFELLOW_IOS_DIR:-Development/homefellow-app-build-android}"
sim="${HOMEFELLOW_APP_SIM:-HF-Droid}"
mailbox="${HOMEFELLOW_MAILBOX:-}"
[ -n "$mailbox" ] || { echo "set HOMEFELLOW_MAILBOX to a test mailbox URL" >&2; exit 64; }
adb="${ADB:-$HOME/Android/Sdk/platform-tools/adb}"
out="$here/out/interop"
which="${1:-both}"
mkdir -p "$out"
cmd="$here/scripts/cmd.sh"
bundle=org.homefellow.app
app="$dir/apps/ios/build/Build/Products/Debug-iphonesimulator/Homefellow.app"

step() { printf '== %s\n' "$*"; }
mac() { ssh -o BatchMode=yes "$host" "$@"; }
fail() { echo "FAIL: $*" >&2; exit 1; }
json() { python3 -c "import json,sys; d=json.load(sys.stdin); print(eval(sys.argv[1]))" "$1"; }

export HOMEFELLOW_IOS_DIR="$dir" HOMEFELLOW_APP_SIM="$sim"
python3 "$root/tools/harness/app.py" up >/dev/null
udid=$(mac "xcrun simctl list devices -j" | python3 -c "
import json,sys
d=[x for r in json.load(sys.stdin)['devices'].values() for x in r if x['name']=='$sim']
assert len(d)==1, d; print(d[0]['udid'])")

step "the driver (a UI test acting on the iPhone app)"
rsync -a --delete "$here/interop/ios-driver/" "$host:$dir/apps/android/interop/ios-driver/"
mac "cd $dir/apps/android/interop/ios-driver && /opt/homebrew/bin/xcodegen generate -q && xcodebuild build-for-testing -project HFDriver.xcodeproj -scheme HFDriver -destination 'platform=iOS Simulator,id=$udid' -derivedDataPath build -quiet" >/dev/null

# Runs one of the driver's tests, with words for it.
drive() {
    t="$1"; shift
    r=$(mac "cd $dir/apps/android/interop/ios-driver && env $* xcodebuild test-without-building -project HFDriver.xcodeproj -scheme HFDriver -destination 'platform=iOS Simulator,id=$udid' -derivedDataPath build -only-testing:HFDriver/Driver/$t 2>&1 | grep -E 'error:|Test Case |TEST (EXECUTE )?(SUCCEEDED|FAILED)|\.xcresult$' | tail -15")
    echo "$r" | grep -q "TEST EXECUTE SUCCEEDED\|TEST SUCCEEDED" || { echo "$r"; fail "the iPhone's $t"; }
}
ishot() {
    mac "cd '$dir' && sh -s -- '$udid'" <"$here/scripts/simulator-shot.sh" >"$out/$1.png"
}
ashot() { "$adb" exec-out screencap -p > "$out/$1.png"; }
fresh_iphone() {
    mac "xcrun simctl terminate $udid $bundle 2>/dev/null; xcrun simctl uninstall $udid $bundle; xcrun simctl install $udid $app"
}
apk="$here/app/build/outputs/apk/debug/app-debug.apk"
# Uninstalled and installed again: `pm clear` answers "Failed" for this app on the Android 16 emulator.
fresh_android() {
    "$adb" uninstall "$bundle" >/dev/null 2>&1 || true
    "$adb" install "$apk" >/dev/null
    "$adb" shell am start -W -n "$bundle/.MainActivity" >/dev/null
}
# Syncs the Android until `$1` (a Python test on the reply of `$2`) holds, for up to three minutes.
android_until() {
    i=0
    while [ $i -lt 18 ]; do
        "$cmd" '{"do":"sync"}' >/dev/null
        if "$cmd" "$2" | json "$1" | grep -q True; then return 0; fi
        sleep 10; i=$((i + 1))
    done
    return 1
}

join_run() {
    step "iPhone: a fresh app sets the Riveras up at $mailbox"
    fresh_iphone
    mac "xcrun simctl launch $udid $bundle -HFSeedMailbox $mailbox -HFPlace today" >/dev/null
    container=$(mac "xcrun simctl get_app_container $udid $bundle data")
    i=0; until mac "test -f '$container/Library/Application Support/seeded'"; do i=$((i+1)); [ $i -lt 120 ] || fail "the Riveras weren't set up"; sleep 1; done
    ishot iphone-riveras

    step "iPhone: invite"
    drive testShowInvite
    link=$(mac "cat '$container/Library/Application Support/last-invite.txt'")
    [ -n "$link" ] || fail "no invite kept"
    ishot iphone-invite

    step "Android: join with the code, as Jo (already one of the Riveras)"
    fresh_android
    t0=$(date +%s)
    "$cmd" "{\"do\":\"join\",\"id\":\"j$(date +%s)\",\"invite\":\"${link#*invite=}\",\"person_later\":true,\"device_name\":\"Jo's tablet\"}" | json 'd["ok"], d.get("error"), d.get("message")'
    "$cmd" "{\"do\":\"set_device_person\",\"id\":\"p$(date +%s)\",\"name\":\"Jo\"}" | json '"existing Jo" if d.get("existing") else d'
    android_until 'len(d["lists"]["people"]) >= 4' '{"do":"home_lists"}' || fail "the Riveras' people never came"
    echo "joined and caught up in $(( $(date +%s) - t0 )) s"
    "$cmd" '{"do":"home_lists"}' | json '[p["name"] for p in d["lists"]["people"]]'
    sleep 2; ashot android-joined

    step "Android adds a to-do; the iPhone shows it"
    "$cmd" "{\"do\":\"add_todo\",\"id\":\"a$(date +%s)\",\"title\":\"Pick up library books\"}" | json 'd["ok"]'
    "$cmd" '{"do":"sync"}' | json 'd["sent"]'
    drive testSeesTodo TEST_RUNNER_HF_TITLE="'Pick up library books'"
    ishot iphone-sees-android-todo

    step "iPhone adds a to-do; the Android shows it"
    drive testAddTodo TEST_RUNNER_HF_TITLE="'Return the permission slip'"
    android_until '"Return the permission slip" in [t["title"] for t in d["todos"]]' '{"do":"todos"}' || fail "the iPhone's to-do never came"
    sleep 2; ashot android-sees-iphone-todo
    echo "PASS: join"
}

start_run() {
    step "Android: a fresh app starts a household"
    fresh_android
    # The staging mailbox limits how often households are started from one place: wait as long as it says.
    while :; do
        r=$("$cmd" "{\"do\":\"start\",\"id\":\"s$(date +%s)\",\"mailbox\":\"$mailbox\",\"household\":\"The Riveras\",\"name\":\"Jo\",\"device_name\":\"Jo's tablet\",\"time_zone\":\"America/Chicago\",\"week_starts\":\"sunday\"}")
        [ "$(echo "$r" | json 'd.get("error")')" = wait_until ] || break
        echo "the mailbox says wait: $(echo "$r" | json 'd["detail"]["retry_after"]')"
        sleep 60
    done
    echo "$r" | json 'd["state"]'
    "$cmd" "{\"do\":\"add_entity\",\"id\":\"e$(date +%s)\",\"entity\":{\"name\":\"Nora\",\"fields\":{\"type\":\"person\",\"role\":\"child\"}}}" | json 'd["ok"]'
    "$cmd" "{\"do\":\"add_entity\",\"id\":\"m$(date +%s)\",\"entity\":{\"name\":\"Sam\",\"fields\":{\"type\":\"person\",\"role\":\"adult\"}}}" | json 'd["ok"]'
    "$cmd" "{\"do\":\"add_todo\",\"id\":\"t$(date +%s)\",\"title\":\"Buy stamps\"}" | json 'd["ok"]'
    "$cmd" '{"do":"sync"}' | json 'd["sent"]'
    link="homefellow://join?invite=$("$cmd" '{"do":"invite","adult":true}' | json 'd["invite"]')"

    step "iPhone: a fresh app joins by the link, as Sam (whom Jo added)"
    fresh_iphone
    drive testJoin "TEST_RUNNER_HF_LINK='$link'" TEST_RUNNER_HF_NAME=Sam
    ishot iphone-joined
    drive testSeesTodo TEST_RUNNER_HF_TITLE="'Buy stamps'"
    android_until 'any(not x["this_device"] and x["person"] for x in d["devices"])' '{"do":"devices"}' || fail "the iPhone never said whose it is, as the Android sees it"

    step "iPhone adds a to-do; the Android shows it"
    drive testAddTodo TEST_RUNNER_HF_TITLE="'Fix the porch light'"
    android_until '"Fix the porch light" in [t["title"] for t in d["todos"]]' '{"do":"todos"}' || fail "the iPhone's to-do never came"
    sleep 2; ashot android-started-sees-iphone
    echo "PASS: start"
}

case "$which" in
    join) join_run ;;
    start) start_run ;;
    both) join_run; start_run ;;
esac
