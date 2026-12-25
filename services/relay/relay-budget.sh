#!/usr/bin/env bash
# The relay's monthly transfer budget (services/relay/README.md, "Transfer budget"). Installed as /usr/local/sbin/relay-budget.
# relay-budget.timer runs `relay-budget check` every 5 minutes.
#
# DigitalOcean counts what a droplet sends to the internet against its monthly transfer. This adds up what the
# machine has sent this month (UTC), from the kernel's byte counters for the interfaces with a default route. Once
# that passes the budget it stops iroh-relay. It starts the relay again when the next month begins, or when the
# budget is lifted for the month. It starts only a relay it stopped itself.
#
# It keeps one small file, /var/lib/relay-budget/state: the month, the bytes sent in it, the last counter reading
# and the boot it was read in, whether it stopped the relay, whether the budget is lifted, and whether the 50%
# and 80% monthly threshold warnings have fired. Nothing about any person, address or device. It logs nothing.
#
# Optional operator alert hook: set RELAY_BUDGET_WARN_CMD to an executable/command; when monthly transfer crosses
# 50% or 80% of the budget (once per threshold per month), it is invoked with:
#   <percent> <month> <sent_bytes> <budget_bytes>
# Hook failures are ignored so alerting never interferes with budget enforcement.
#
# usage: relay-budget [check]   update the month's total, then stop or start the relay (prints nothing)
#        relay-budget status    the same, then print the month's total
#        relay-budget lift      no budget for the rest of this month: starts the relay if the budget stopped it
#
# relay-budget-test.sh runs it against fake counters through RELAY_BUDGET_ROOT, RELAY_BUDGET_MONTH,
# RELAY_BUDGET_SYSTEMCTL, RELAY_BUDGET_GB and RELAY_BUDGET_WARN_CMD.
set -euo pipefail
umask 077

# The budget, in GB (10^9 bytes) sent a month. The droplet includes 500 GB.
budget_gb=${RELAY_BUDGET_GB:-450}

root=${RELAY_BUDGET_ROOT:-}
month=${RELAY_BUDGET_MONTH:-$(date -u +%Y-%m)}
systemctl=${RELAY_BUDGET_SYSTEMCTL:-systemctl}
warn_cmd=${RELAY_BUDGET_WARN_CMD:-}
state_dir=$root/var/lib/relay-budget
state=$state_dir/state
budget=$((budget_gb * 1000000000))

fail() {
    printf 'relay-budget: %s\n' "$*" >&2
    exit 1
}

command=${1:-check}
case "$command" in
    check | status | lift) ;;
    *) fail "unknown command $command (check, status or lift)" ;;
esac
[[ $budget_gb =~ ^[0-9]+$ ]] || fail "the budget isn't a whole number of GB: $budget_gb"
[[ $month =~ ^[0-9]{4}-[0-9]{2}$ ]] || fail "not a month: $month"

# The interfaces with a default route, IPv4 or IPv6: the ones that reach the internet.
interfaces() {
    local iface dest mask prefix _
    while read -r iface dest _ _ _ _ _ mask _; do
        if [ "$dest" = 00000000 ] && [ "$mask" = 00000000 ]; then
            printf '%s\n' "$iface"
        fi
    done < "$root/proc/net/route"
    if [ -r "$root/proc/net/ipv6_route" ]; then
        while read -r dest prefix _ _ _ _ _ _ _ iface; do
            if [ "$dest" = 00000000000000000000000000000000 ] && [ "$prefix" = 00 ] && [ "$iface" != lo ]; then
                printf '%s\n' "$iface"
            fi
        done < "$root/proc/net/ipv6_route"
    fi
}

# Bytes sent by those interfaces since the machine started.
counter() {
    local sum=0 iface value found=""
    while read -r iface; do
        [ -n "$iface" ] || continue
        value=$(< "$root/sys/class/net/$iface/statistics/tx_bytes")
        [[ $value =~ ^[0-9]+$ ]] || fail "$iface: unreadable tx_bytes"
        sum=$((sum + value))
        found=1
    done < <(interfaces | sort -u)
    [ -n "$found" ] || fail "no interface with a default route"
    printf '%s\n' "$sum"
}

mkdir -p "$state_dir"
exec 9< "$state_dir"
flock 9

boot=$(< "$root/proc/sys/kernel/random/boot_id")
now=$(counter)

# The state, as it was. Anything unreadable counts as no state.
s_month="" s_sent=0 s_boot="" s_counter=0 s_stopped=0 s_lifted=0 s_warn50=0 s_warn80=0
if [ -f "$state" ]; then
    while IFS='=' read -r key value; do
        case "$key" in
            month) [[ $value =~ ^[0-9]{4}-[0-9]{2}$ ]] && s_month=$value ;;
            sent) [[ $value =~ ^[0-9]+$ ]] && s_sent=$value ;;
            boot) [[ $value =~ ^[0-9a-f-]+$ ]] && s_boot=$value ;;
            counter) [[ $value =~ ^[0-9]+$ ]] && s_counter=$value ;;
            stopped) [[ $value =~ ^[01]$ ]] && s_stopped=$value ;;
            lifted) [[ $value =~ ^[01]$ ]] && s_lifted=$value ;;
            warn50) [[ $value =~ ^[01]$ ]] && s_warn50=$value ;;
            warn80) [[ $value =~ ^[01]$ ]] && s_warn80=$value ;;
        esac
    done < "$state"
fi

# What was sent since the last reading. The counters start from zero at boot, and an interface that's reset or
# replaced starts again too. Then everything the counter holds is new. With no state, that's everything since boot.
if [ -n "$s_boot" ] && [ "$s_boot" = "$boot" ] && [ "$now" -ge "$s_counter" ]; then
    delta=$((now - s_counter))
else
    delta=$now
fi

# A new month starts from zero, with the budget and warning thresholds in place again.
if [ "$s_month" != "$month" ]; then
    s_sent=0
    s_lifted=0
    s_warn50=0
    s_warn80=0
fi
sent=$((s_sent + delta))
lifted=$s_lifted
[ "$command" = lift ] && lifted=1
stopped=$s_stopped
warn50=$s_warn50
warn80=$s_warn80

# Once-per-month warning hooks at 50% and 80% of the budget, before the hard stop.
if [ "$budget" -gt 0 ]; then
    if [ "$warn50" = 0 ] && [ "$sent" -ge $((budget * 50 / 100)) ]; then
        warn50=1
        if [ -n "$warn_cmd" ]; then
            "$warn_cmd" 50 "$month" "$sent" "$budget" || true
        fi
    fi
    if [ "$warn80" = 0 ] && [ "$sent" -ge $((budget * 80 / 100)) ]; then
        warn80=1
        if [ -n "$warn_cmd" ]; then
            "$warn_cmd" 80 "$month" "$sent" "$budget" || true
        fi
    fi
fi

if [ "$lifted" = 0 ] && [ "$sent" -gt "$budget" ]; then
    # Over budget. A relay started by hand while over is stopped again: `relay-budget lift` keeps it running.
    if "$systemctl" is-active --quiet iroh-relay; then
        "$systemctl" stop iroh-relay
        stopped=1
    fi
elif [ "$stopped" = 1 ]; then
    "$systemctl" start iroh-relay
    stopped=0
fi

printf 'month=%s\nsent=%s\nboot=%s\ncounter=%s\nstopped=%s\nlifted=%s\nwarn50=%s\nwarn80=%s\n' \
    "$month" "$sent" "$boot" "$now" "$stopped" "$lifted" "$warn50" "$warn80" > "$state.new"
mv -f "$state.new" "$state"

if [ "$command" != check ]; then
    tenths=$((sent / 100000000))
    if [ "$lifted" = 1 ]; then
        limit="no budget for the rest of the month"
    else
        limit="a budget of $budget_gb GB"
    fi
    if "$systemctl" is-active --quiet iroh-relay; then
        relay="running"
    elif [ "$stopped" = 1 ]; then
        relay="stopped by the budget until the month ends"
    else
        relay="not running"
    fi
    printf '%s: %d.%d GB sent, %s. The relay is %s.\n' "$month" $((tenths / 10)) $((tenths % 10)) "$limit" "$relay"
fi
