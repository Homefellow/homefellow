#!/usr/bin/env bash
# Tests relay-budget.sh's counting on any Linux machine, without a relay (check-config.sh runs it; services/relay/README.md).
# It feeds the script fake byte counters, boots and months in a temporary folder, with a stand-in for systemctl.
# Changes nothing outside that folder.
set -euo pipefail
cd "$(dirname "$0")"

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
mkdir -p "$root/proc/net" "$root/proc/sys/kernel/random" "$root/bin"
mkdir -p "$root/sys/class/net/eth0/statistics" "$root/sys/class/net/eth1/statistics"

# eth0 has the default routes (IPv4 and IPv6). eth1 is a private network, which isn't counted.
printf 'Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n' > "$root/proc/net/route"
printf 'eth0\t00000000\t0100000A\t0003\t0\t0\t0\t00000000\t0\t0\t0\n' >> "$root/proc/net/route"
printf 'eth1\t0000140A\t00000000\t0001\t0\t0\t0\t0000FFFF\t0\t0\t0\n' >> "$root/proc/net/route"
zero=00000000000000000000000000000000
{
    printf '%s 00 %s 00 fe800000000000000000000000000001 00000400 00000001 00000000 00000003 eth0\n' $zero $zero
    printf '%s 00 %s 00 %s ffffffff 00000001 00000000 00200200 lo\n' $zero $zero $zero
} > "$root/proc/net/ipv6_route"

# The stand-in for systemctl: iroh-relay's state is a file, and every stop and start is written down.
cat > "$root/bin/systemctl" <<'FAKE'
#!/usr/bin/env bash
set -euo pipefail
case "$*" in
    "is-active --quiet iroh-relay") [ "$(cat "$FAKE_ROOT/relay")" = active ] ;;
    "stop iroh-relay") echo inactive > "$FAKE_ROOT/relay"; echo stop >> "$FAKE_ROOT/calls" ;;
    "start iroh-relay") echo active > "$FAKE_ROOT/relay"; echo start >> "$FAKE_ROOT/calls" ;;
    *) echo "fake systemctl: unexpected $*" >&2; exit 2 ;;
esac
FAKE
chmod 0755 "$root/bin/systemctl"
echo active > "$root/relay"
: > "$root/calls"

export FAKE_ROOT=$root RELAY_BUDGET_ROOT=$root RELAY_BUDGET_SYSTEMCTL=$root/bin/systemctl RELAY_BUDGET_GB=10
GB=1000000000
MB=1000000
failures=0
step=""

# The machine's state: the boot, eth0's and eth1's counters and the month.
machine() {
    echo "$1" > "$root/proc/sys/kernel/random/boot_id"
    echo "$2" > "$root/sys/class/net/eth0/statistics/tx_bytes"
    echo "$3" > "$root/sys/class/net/eth1/statistics/tx_bytes"
    export RELAY_BUDGET_MONTH=$4
}

run() {
    local out
    out=$(./relay-budget.sh "$@" 2>&1) || { echo "FAIL $step: relay-budget $* failed: $out"; failures=$((failures + 1)); }
    if [ "${1:-check}" = check ] && [ -n "$out" ]; then
        echo "FAIL $step: check printed \"$out\""
        failures=$((failures + 1))
    fi
}

expect() {
    local sent=$1 relay=$2 calls=$3 have_sent have_relay have_calls
    have_sent=$(sed -n 's/^sent=//p' "$root/var/lib/relay-budget/state")
    have_relay=$(cat "$root/relay")
    have_calls=$(paste -sd, "$root/calls")
    if [ "$have_sent" = "$sent" ] && [ "$have_relay" = "$relay" ] && [ "$have_calls" = "$calls" ]; then
        echo "ok   $step"
    else
        echo "FAIL $step: sent $have_sent, relay $have_relay, calls [$have_calls];" \
            "expected $sent, $relay, [$calls]"
        failures=$((failures + 1))
    fi
}

boot_a=11111111-1111-1111-1111-111111111111
boot_b=22222222-2222-2222-2222-222222222222
boot_c=33333333-3333-3333-3333-333333333333

step="first run counts everything since boot"
machine $boot_a $((1 * GB)) $((7 * GB)) 2026-11
run
expect $((1 * GB)) active ""

step="adds what was sent since; eth1 isn't counted"
machine $boot_a $((4 * GB)) $((9 * GB)) 2026-11
run
expect $((4 * GB)) active ""

step="a reboot: the counter starts again from zero"
machine $boot_b $((500 * MB)) 0 2026-11
run
expect $((4500 * MB)) active ""

step="at the budget, not past it: still running"
machine $boot_b $((6000 * MB)) 0 2026-11
run
expect $((10 * GB)) active ""

step="past the budget: stopped"
machine $boot_b $((6000 * MB + 1)) 0 2026-11
run
expect $((10 * GB + 1)) inactive "stop"

step="still over: stays stopped, no second stop"
machine $boot_b $((6100 * MB)) 0 2026-11
run
expect $((10100 * MB)) inactive "stop"

step="started by hand while over: stopped again"
echo active > "$root/relay"
run
expect $((10100 * MB)) inactive "stop,stop"

step="a counter that went back without a reboot counts from zero"
machine $boot_b $((200 * MB)) 0 2026-11
run
expect $((10300 * MB)) inactive "stop,stop"

step="status prints the month"
out=$(./relay-budget.sh status)
want="2026-11: 10.3 GB sent, a budget of 10 GB. The relay is stopped by the budget until the month ends."
if [ "$out" = "$want" ]; then echo "ok   $step"; else
    echo "FAIL $step: \"$out\""
    failures=$((failures + 1))
fi
step="status stops nothing more"
expect $((10300 * MB)) inactive "stop,stop"

step="a new month: from zero, started again"
machine $boot_b $((300 * MB)) 0 2026-12
run
expect $((100 * MB)) active "stop,stop,start"

step="a reboot in the new month"
machine $boot_c $((2 * GB)) 0 2026-12
run
expect $((2100 * MB)) active "stop,stop,start"

step="over again in the new month: stopped"
machine $boot_c $((12 * GB)) 0 2026-12
run
expect $((12100 * MB)) inactive "stop,stop,start,stop"

step="lift: started again"
run lift
expect $((12100 * MB)) active "stop,stop,start,stop,start"
step="lifted: stays running past the budget"
machine $boot_c $((20 * GB)) 0 2026-12
run
expect $((20100 * MB)) active "stop,stop,start,stop,start"

step="a reboot and a new month at once: the budget is back"
machine $boot_a $((11 * GB)) 0 2027-01
run
expect $((11 * GB)) inactive "stop,stop,start,stop,start,stop"

step="a new month: started again, being over before"
machine $boot_a $((12 * GB)) 0 2027-02
run
expect $((1 * GB)) active "stop,stop,start,stop,start,stop,start"
step="a relay stopped by hand isn't started by a new month"
"$root/bin/systemctl" stop iroh-relay
: > "$root/calls"
machine $boot_a $((13 * GB)) 0 2027-03
run
expect $((1 * GB)) inactive ""

step="an unreadable state file counts as none"
echo 'month=garbage' > "$root/var/lib/relay-budget/state"
machine $boot_a $((14 * GB)) 0 2027-03
run
expect $((14 * GB)) inactive ""

step="the state holds only its eight keys"
keys=$(cut -d= -f1 "$root/var/lib/relay-budget/state" | paste -sd,)
if [ "$keys" = "month,sent,boot,counter,stopped,lifted,warn50,warn80" ]; then echo "ok   $step"; else
    echo "FAIL $step: $keys"
    failures=$((failures + 1))
fi

step="50% and 80% threshold warnings fire once per month and reset on new month"
cat > "$root/bin/warn-hook" <<'WARN'
#!/usr/bin/env bash
printf '%s %s %s %s\n' "$1" "$2" "$3" "$4" >> "$FAKE_ROOT/warns"
WARN
chmod 0755 "$root/bin/warn-hook"
: > "$root/warns"
rm -f "$root/var/lib/relay-budget/state"
echo active > "$root/relay"
: > "$root/calls"
export RELAY_BUDGET_WARN_CMD=$root/bin/warn-hook
# Below 50% (4 GB of 10 GB): no warning.
machine $boot_a $((4 * GB)) 0 2027-04
run
# Cross 50% (5 GB): fires 50 once.
machine $boot_a $((5 * GB)) 0 2027-04
run
# Still between 50% and 80% (7 GB): no duplicate warning.
machine $boot_a $((7 * GB)) 0 2027-04
run
# Cross 80% (8 GB): fires 80 once.
machine $boot_a $((8 * GB)) 0 2027-04
run
# Still above 80% (9 GB): no duplicate warning.
machine $boot_a $((9 * GB)) 0 2027-04
run
# New month jumping straight to 90%: fires both 50 and 80 once for the new month.
machine $boot_b $((9 * GB)) 0 2027-05
run
got_warns=$(paste -sd';' "$root/warns")
want_warns="50 2027-04 $((5 * GB)) $((10 * GB));80 2027-04 $((8 * GB)) $((10 * GB));50 2027-05 $((9 * GB)) $((10 * GB));80 2027-05 $((9 * GB)) $((10 * GB))"
if [ "$got_warns" = "$want_warns" ]; then echo "ok   $step"; else
    echo "FAIL $step: got [$got_warns], expected [$want_warns]"
    failures=$((failures + 1))
fi

step="a failing warning hook does not prevent stopping the relay"
cat > "$root/bin/warn-fail" <<'WARN'
#!/usr/bin/env bash
exit 1
WARN
chmod 0755 "$root/bin/warn-fail"
export RELAY_BUDGET_WARN_CMD=$root/bin/warn-fail
machine $boot_c $((11 * GB)) 0 2027-06
run
expect $((11 * GB)) inactive "stop"
unset RELAY_BUDGET_WARN_CMD

step="the state folder holds only the state"
files=$(ls -A "$root/var/lib/relay-budget")
if [ "$files" = state ]; then echo "ok   $step"; else
    echo "FAIL $step: $files"
    failures=$((failures + 1))
fi

[ "$failures" = 0 ] || { echo "relay-budget: $failures failed" >&2; exit 1; }
echo "relay-budget: every step passed"
