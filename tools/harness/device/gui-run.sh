#!/bin/bash
# Runs a command on the build Mac inside the logged-in user's own session (as a launchd job), printing its output
# as it goes and exiting with its status. tools/harness/device.py uses it for the iOS device build: signing with
# the "Apple Development" identity and fetching a profile both need the login Keychain, which an ssh session
# can't open (codesign says errSecInternalComponent there). Needs someone logged in at the Mac.
#
#   tools/harness/device/gui-run.sh <command> [args...]
#
# HF_MAILBOX_ADDRESS, HF_BUILD_LABEL, HF_MODEL_BASE_URL, HF_DEVICE_BUILD_NUMBER, HF_WAKE_RELAY and
# HOMEFELLOW_VOICE_LOCAL are passed on when set.
# Closing the ssh session (or Ctrl-C) removes the job, which stops the command.
set -euo pipefail
[ "$#" -ge 1 ] || { echo "usage: gui-run.sh <command> [args...]" >&2; exit 64; }
work="$(mktemp -d /tmp/hf-device-job.XXXXXX)"
label="org.homefellow.harness.device.${work##*.}"
q() { printf '%q' "$1"; }
{
    echo '#!/bin/bash'
    # launchd may start a job again when it ends: it runs once.
    echo "[ -e $(q "$work/started") ] && exit 0"
    echo "touch $(q "$work/started")"
    for v in HF_MAILBOX_ADDRESS HF_BUILD_LABEL HF_MODEL_BASE_URL HF_DEVICE_BUILD_NUMBER HF_WAKE_RELAY HOMEFELLOW_VOICE_LOCAL; do
        if [ -n "${!v+set}" ]; then printf 'export %s=%q\n' "$v" "${!v}"; fi
    done
    echo "cd $(q "$PWD")"
    printf '%q ' "$@"
    echo "> $(q "$work/log") 2>&1"
    echo "echo \$? > $(q "$work/rc.tmp") && mv $(q "$work/rc.tmp") $(q "$work/rc")"
} > "$work/job.sh"
: > "$work/log"

tailer=""
cleanup() {
    launchctl remove "$label" 2>/dev/null || true
    [ -z "$tailer" ] || kill "$tailer" 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 130' INT TERM HUP

launchctl submit -l "$label" -- /bin/bash "$work/job.sh"
tail -n +1 -f "$work/log" &
tailer=$!
while [ ! -f "$work/rc" ]; do sleep 2; done
sleep 1
exit "$(cat "$work/rc")"
