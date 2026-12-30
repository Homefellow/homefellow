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
cleanup() {
    if [[ -n "$pid" ]]; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" || true
    fi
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
    port=$(python3 - <<'PY'
import socket
for port in range(5554,5680,2):
    try:
        with socket.socket() as adb, socket.socket() as console:
            adb.bind(("127.0.0.1", port + 1))
            console.bind(("127.0.0.1", port))
            print(port)
            break
    except OSError:
        continue
else:
    raise RuntimeError("No available emulator port")
PY
)
    export ANDROID_SERIAL="emulator-$port"
    emulator -avd "$name" -port "$port" -no-window -no-snapshot -no-audio -no-boot-anim \
        -gpu swiftshader -cores 2 -memory 3072 -camera-back none -camera-front none -no-metrics &
    pid=$!
    for _ in {1..240}; do
        kill -0 "$pid"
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
    kill "$pid"
    wait "$pid" || true
    pid=
    # The next emulator needs room for its own writable system image.
    avdmanager delete avd --name "$name"
done
