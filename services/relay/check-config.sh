#!/usr/bin/env bash
# Checks the relay's systemd units, its journald drop-in and its transfer budget on any Linux machine with systemd,
# without a relay (CI runs it; services/relay/README.md). Changes nothing outside a temporary folder.
#   - iroh-relay.service passes `systemd-analyze verify` with a stand-in binary, with no warnings at all;
#   - so do relay-budget.service and relay-budget.timer, which remote.sh installs where they expect;
#   - relay-budget.sh counts right (relay-budget-test.sh, with fake counters);
#   - journald.conf uses only keys journald knows;
#   - the folder remote.sh installs journald.conf to is one journald reads: its settings show in journald's config.
set -euo pipefail
cd "$(dirname "$0")"

fail() {
    printf 'relay config: %s\n' "$*" >&2
    exit 1
}

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT

# Check each placeholder independently. --check-config never runs the installer.
sed 's/relay.example.org/relay.test.invalid/' iroh-relay.toml > "$root/host.toml"
sed 's/operator@example.org/operator@test.invalid/' iroh-relay.toml > "$root/contact.toml"
for example in iroh-relay.toml "$root/host.toml" "$root/contact.toml"; do
    if ./setup.sh --check-config "$example" 2>"$root/error"; then
        fail "accepted an example hostname or contact"
    fi
    grep -q 'replace the example tls\.' "$root/error" || fail "unexpected template error"
done
sed 's/example.org/test.invalid/g' iroh-relay.toml > "$root/operator.toml"
./setup.sh --check-config "$root/operator.toml"

# The unit, in a root of its own with the system's units and a stand-in for the binary.
mkdir -p "$root/etc/systemd/system" "$root/usr/local/bin" "$root/usr/lib/systemd"
cp -a /usr/lib/systemd/system "$root/usr/lib/systemd/"
printf '#!/bin/sh\n' > "$root/usr/local/bin/iroh-relay"
chmod 0755 "$root/usr/local/bin/iroh-relay"
cp iroh-relay.service "$root/etc/systemd/system/"
# Unknown keys are only warnings to systemd-analyze, so anything it says about our units fails. What it says about the
# host's own units (GitHub's runners link dracut's from outside the root) isn't ours to check.
ours() { grep -E '(iroh-relay|relay-budget)' || true; }
said=$(systemd-analyze verify --man=no --root="$root" /etc/systemd/system/iroh-relay.service 2>&1) || fail "$(ours <<< "$said")"
said=$(ours <<< "$said")
[ -z "$said" ] || fail "$said"
echo "iroh-relay.service: verified"

# The transfer budget's units, the same way, with a stand-in for the script.
mkdir -p "$root/usr/local/sbin"
printf '#!/bin/sh\n' > "$root/usr/local/sbin/relay-budget"
chmod 0755 "$root/usr/local/sbin/relay-budget"
cp relay-budget.service relay-budget.timer "$root/etc/systemd/system/"
said=$(systemd-analyze verify --man=no --root="$root" /etc/systemd/system/relay-budget.service \
    /etc/systemd/system/relay-budget.timer 2>&1) || fail "$(ours <<< "$said")"
said=$(ours <<< "$said")
[ -z "$said" ] || fail "$said"
echo "relay-budget.service, relay-budget.timer: verified"
# remote.sh installs the script where the unit runs it, and the units where they're said to be installed.
exec_path=$(sed -n 's|^ExecStart=\([^ ]*\) .*|\1|p' relay-budget.service)
grep -qx "install .* relay-budget\.sh $exec_path" remote.sh || fail "remote.sh doesn't install relay-budget.sh as $exec_path"
for unit in relay-budget.service relay-budget.timer; do
    grep -qx "install .* $unit /etc/systemd/system/$unit" remote.sh || fail "remote.sh doesn't install $unit"
    grep -qF "Installed as" "$unit" || fail "$unit's header doesn't say where it's installed"
done
for file in relay-budget.sh relay-budget.service relay-budget.timer; do
    grep -qF "\"\$here/$file\"" setup.sh || fail "setup.sh doesn't copy $file"
done
echo "relay-budget: installed where its units expect"

# The budget's counting, against fake counters.
./relay-budget-test.sh > /dev/null || { ./relay-budget-test.sh >&2 || true; fail "relay-budget-test.sh failed"; }
echo "relay-budget: counting tested (relay-budget-test.sh)"

# journald's keys (journald.conf(5), systemd 255).
known=" Storage Compress Seal SplitMode SyncIntervalSec RateLimitIntervalSec RateLimitBurst SystemMaxUse
SystemKeepFree SystemMaxFileSize SystemMaxFiles RuntimeMaxUse RuntimeKeepFree RuntimeMaxFileSize RuntimeMaxFiles
MaxFileSec MaxRetentionSec ForwardToSyslog ForwardToKMsg ForwardToConsole ForwardToWall ForwardToSocket TTYPath
MaxLevelStore MaxLevelSyslog MaxLevelKMsg MaxLevelConsole MaxLevelWall MaxLevelSocket LineMax ReadKMsg Audit "
known=${known//$'\n'/ }
section=""
while IFS= read -r line; do
    case "$line" in
        '' | '#'* | ';'*) ;;
        '['*']') section=$line ;;
        *=*)
            key=${line%%=*}
            [ "$section" = "[Journal]" ] || fail "journald.conf: $key is outside [Journal]"
            [[ $known == *" $key "* ]] || fail "journald.conf: journald has no key $key"
            ;;
        *) fail "journald.conf: can't read \"$line\"" ;;
    esac
done < journald.conf
echo "journald.conf: every key known"

# Where remote.sh puts it, and that journald reads it from there.
dest=$(sed -n 's|^install .* journald\.conf \(/[^ ]*\)$|\1|p' remote.sh)
[ -n "$dest" ] || fail "remote.sh doesn't install journald.conf"
grep -qF "Installed as $dest." journald.conf || fail "journald.conf's header doesn't say it's installed as $dest"
mkdir -p "$root$(dirname "$dest")"
cp journald.conf "$root$dest"
shown=$(systemd-analyze --root="$root" cat-config systemd/journald.conf 2>&1)
grep -qx 'Storage=none' <<< "$shown" || fail "journald doesn't read $dest: $shown"
echo "journald.conf: read by journald from $dest"
