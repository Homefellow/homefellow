#!/bin/sh
# Runs one core command in the debug app on the emulator or device adb sees, and prints the reply:
#   apps/android/scripts/cmd.sh '{"do":"status"}'
# The app must be installed (a debug build); it's started if it isn't running. ANDROID_SERIAL picks the device.
set -eu
adb="${ADB:-$HOME/Android/Sdk/platform-tools/adb}"
json="$1"
name="r$$"
b64=$(printf '%s' "$json" | base64 -w0)
"$adb" shell run-as org.homefellow.app rm -f "files/debug-replies/$name.json"
"$adb" shell am broadcast -n org.homefellow.app/.DebugCommands --es json "$b64" --es reply "$name" >/dev/null
# A sync can wait on the network: up to three minutes.
i=0
while [ $i -lt 1800 ]; do
    if "$adb" shell run-as org.homefellow.app cat "files/debug-replies/$name.json" 2>/dev/null; then
        echo
        "$adb" shell run-as org.homefellow.app rm -f "files/debug-replies/$name.json"
        exit 0
    fi
    sleep 0.1
    i=$((i + 1))
done
echo "no reply in time" >&2
exit 3
