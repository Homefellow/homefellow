#!/usr/bin/env bash
# Run on a Linux KVM host with the SDK image installed and two debug APKs built.
set -euo pipefail
cd "$(dirname "$0")/../../.."
if [[ $# == 1 && $1 == --mixed ]]; then
    profiles=(mixed)
elif [[ $# == 1 && -n $1 ]]; then
    profiles=(phone tablet)
elif [[ $# == 2 && -n $1 && $1 != --mixed && ( $2 == phone || $2 == tablet ) ]]; then
    profiles=("$2")
else
    echo "usage: $0 OUTPUT_DIR [phone|tablet] | --mixed" >&2
    exit 64
fi
export PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$ANDROID_HOME/cmdline-tools/latest/bin:$PATH"
python3 -IB apps/android/scripts/verify-assets.py apps/android/app/build/outputs/apk/debug/app-debug.apk
if [[ $1 == --mixed ]]; then
    apk=apps/android/app/build/outputs/apk/debug/app-debug.apk
    previous=$apk
    if [[ -n ${HF_ANDROID_PREVIOUS_APK:-} || -n ${HF_ANDROID_PREVIOUS_SHA256:-} ]]; then
        previous=${HF_ANDROID_PREVIOUS_APK:?}
        digest=$(sha256sum "$previous" | cut -d ' ' -f 1)
        if [[ $digest != "${HF_ANDROID_PREVIOUS_SHA256:?}" ]] || cmp -s "$previous" "$apk"; then
            echo "Expected a distinct earlier debug APK with its recorded digest" >&2
            exit 1
        fi
    else
        echo "Android reinstall control on the current APK. No historical upgrade claimed."
    fi
    cargo build --locked -p homefellow-cli
fi
image="system-images;android-${HF_ANDROID_API:-36};google_apis;x86_64"
export ANDROID_AVD_HOME
ANDROID_AVD_HOME=$(mktemp -d)
pid=
server_pid=
stop_server() {
    if [[ -n "$server_pid" ]]; then
        kill "$server_pid" 2>/dev/null || true
        wait "$server_pid" || true
        server_pid=
    fi
}
cleanup() {
    if [[ -n "$pid" ]]; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" || true
    fi
    stop_server
    rm -rf "$ANDROID_AVD_HOME"
}
trap cleanup EXIT
cargo build --locked -p homefellow-mailbox
for profile in "${profiles[@]}"; do
    model=pixel_7
    if [[ "$profile" != phone ]]; then model=pixel_tablet; fi
    name="hf_${profile}_$$"
    echo no | avdmanager create avd -k "$image" --name "$name" --device "$model"
    if [[ ${GITHUB_ACTIONS:-} == true && "$model" == pixel_tablet ]]; then
        # Keep the Pixel Tablet's 1280 x 800 dp viewport. The hosted runner
        # renders in software, so draw one pixel per dp instead of four.
        sed -i -e 's/^hw.lcd.width=.*/hw.lcd.width=1280/' \
               -e 's/^hw.lcd.height=.*/hw.lcd.height=800/' \
               -e 's/^hw.lcd.density=.*/hw.lcd.density=160/' "$ANDROID_AVD_HOME/$name.avd/config.ini"
    fi
    port=$(python3 - "$profile" "${HF_ISOLATED_ADB:-0}" <<'PY'
import socket
import sys

# Give isolated workers disjoint port pairs outside the shared server's scan.
isolated = sys.argv[2] == "1"
first = 5586 if isolated else 5554
if isolated and sys.argv[1] == "tablet":
    first += 2
for port in range(first, 5680, 4 if isolated else 2):
    try:
        with socket.socket() as adb, socket.socket() as console:
            adb.bind(("127.0.0.1", port + 1))
            console.bind(("127.0.0.1", port))
            if isolated:
                with socket.socket() as server:
                    server.bind(("127.0.0.1", port + 10000))
            print(port)
            break
    except OSError:
        continue
else:
    raise RuntimeError("No available emulator port")
PY
)
    export ANDROID_SERIAL="emulator-$port"
    ports=(-port "$port")
    if [[ ${HF_ISOLATED_ADB:-0} == 1 ]]; then
        ports=(-ports "$port,$((port+1))")
        # A shared daemon can disappear with the developer session that
        # started it. Wait for this child to confirm its own loopback bind.
        unset ADB_SERVER_SOCKET ANDROID_ADB_SERVER_ADDRESS
        export ANDROID_ADB_SERVER_PORT=$((port + 10000))
        coproc {
            export ADB_LOCAL_TRANSPORT_MAX_PORT=5554 ADB_MDNS_AUTO_CONNECT=0
            exec adb --one-device "$ANDROID_SERIAL" -L "tcp:localhost:$ANDROID_ADB_SERVER_PORT" \
                server nodaemon --reply-fd 3 3>&1 1>&2
        }
        server_pid=$COPROC_PID
        read -r -t 10 -u "${COPROC[0]}" reply
        [[ "$reply" == OK ]]
    fi
    emulator -avd "$name" "${ports[@]}" -no-window -no-snapshot -no-audio -no-boot-anim \
        -gpu swiftshader -cores 2 -memory 3072 -camera-back none -camera-front none -no-metrics &
    pid=$!
    for _ in {1..240}; do
        kill -0 "$pid"
        if [[ -n "$server_pid" ]]; then kill -0 "$server_pid"; fi
        if [[ $(adb shell getprop sys.boot_completed 2>/dev/null | tr -d '\r') == 1 ]]; then break; fi
        sleep 1
    done
    [[ $(adb shell getprop sys.boot_completed | tr -d '\r') == 1 ]]
    [[ $(adb emu avd name | head -1 | tr -d '\r') == "$name" ]]
    # Some API 36 images have no phone service. Turn off the radios through
    # Connectivity and verify the device is offline before installing either APK.
    adb shell cmd connectivity airplane-mode enable
    adb shell svc wifi disable
    for _ in {1..30}; do
        if [[ $(adb shell settings get global airplane_mode_on) == 1 ]] &&
            adb shell dumpsys connectivity | grep -E 'Active default network: none'; then
            break
        fi
        sleep 1
    done
    [[ $(adb shell settings get global airplane_mode_on) == 1 ]]
    adb shell dumpsys connectivity | grep -E 'Active default network: none'
    if [[ ${GITHUB_ACTIONS:-} == true && "$model" == pixel_tablet ]]; then
        adb shell wm size | grep -F 'Physical size: 1280x800'
        adb shell wm density | grep -F 'Physical density: 160'
    fi
    adb shell input keyevent KEYCODE_WAKEUP
    adb shell wm dismiss-keyguard
    if [[ $profile == mixed ]]; then
        bin="${CARGO_TARGET_DIR:-target}/debug"
        python3 -IB tools/harness/upgrade.py --avd "$name" --previous "$previous" --candidate "$apk" \
            --peer "$bin/homefellow-cli" --mailbox "$bin/homefellow-mailbox"
    else
        python3 tools/harness/ask_cards.py python3 tools/harness/android_tests.py "$profile" \
            --avd "$name" --revision "$(git rev-parse HEAD)" --output "${1:?output directory}/android-$profile.json"
    fi
    if [[ -n "$server_pid" ]]; then kill -0 "$server_pid"; fi
    kill "$pid"
    wait "$pid" || true
    pid=
    stop_server
    # The next emulator needs room for its own writable system image.
    avdmanager delete avd --name "$name"
done
