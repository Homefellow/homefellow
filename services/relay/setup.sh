#!/usr/bin/env bash
# Set up (or update) Homefellow's iroh relay on a fresh Ubuntu 24.04 machine (services/relay/README.md).
#
# usage: services/relay/setup.sh ADMIN@HOST --config PATH [--binary PATH]
#        services/relay/setup.sh --check-config PATH
#        services/relay/setup.sh ADMIN@HOST --rollback
#   Builds the official iroh-relay server here (never on the small relay machine), at the version
#   in relay.pins. Copies it with its checksum, the config, the units and the budget, then runs
#   remote.sh there with sudo. ADMIN is the machine's admin account, one that can use sudo.
#   --binary PATH  use an iroh-relay binary built already (its checksum is taken here).
#   --rollback     restore /usr/local/bin/iroh-relay.prev (and prior config) and restart the relay.
#
# Idempotent: rerun it to update the binary or the config.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
target=${1:?usage: setup.sh ADMIN@HOST --config PATH [--binary PATH] or ADMIN@HOST --rollback}
shift
binary=""
config=""
rollback=0
if [ "$target" = --check-config ]; then
    [ "$#" -eq 1 ] || { echo "usage: setup.sh --check-config PATH" >&2; exit 2; }
    config=$1
    shift
elif [[ "$target" == -* ]]; then
    echo "setup.sh: expected ADMIN@HOST" >&2
    exit 2
fi
while [ $# -gt 0 ]; do
    case "$1" in
        --config) config=${2:?--config needs a path}; shift ;;
        --binary) binary=${2:?--binary needs a path}; shift ;;
        --rollback) rollback=1 ;;
        *) echo "setup.sh: unknown argument $1" >&2; exit 2 ;;
    esac
    shift
done

if [ "$rollback" -eq 1 ]; then
    [ -z "$config$binary" ] || { echo "use --rollback alone" >&2; exit 2; }
    echo "Rolling back iroh-relay on $target to previous known-good binary..."
    # shellcheck disable=SC2016
    ssh -t "$target" 'sudo bash -euo pipefail -c '\''
        [ -x /usr/local/bin/iroh-relay.prev ] || { echo "No /usr/local/bin/iroh-relay.prev found" >&2; exit 1; }
        cp -p /usr/local/bin/iroh-relay.prev /usr/local/bin/iroh-relay.rollback
        mv /usr/local/bin/iroh-relay.rollback /usr/local/bin/iroh-relay
        if [ -f /etc/iroh-relay/iroh-relay.toml.prev ]; then
            cp -p /etc/iroh-relay/iroh-relay.toml.prev /etc/iroh-relay/iroh-relay.toml
        fi
        systemctl restart iroh-relay
        sleep 2
        systemctl is-active --quiet iroh-relay
        /usr/local/bin/iroh-relay --version
        systemctl --no-pager --lines=10 status iroh-relay
    '\'''
    exit 0
fi

version=$(sed -n 's/^iroh_relay *= *"\(.*\)"/\1/p' "$here/relay.pins")
[ -n "$version" ] || { echo "setup.sh: no iroh_relay version in relay.pins" >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/payload"
: "${config:?pass --config PATH to a copy of iroh-relay.toml with your own hostname and contact}"
cp -- "$config" "$work/payload/iroh-relay.toml"
# Check the copy that will actually be installed, before building or contacting the host.
python3 -IB - "$work/payload/iroh-relay.toml" <<'PY'
import sys
import tomllib

with open(sys.argv[1], "rb") as source:
    tls = tomllib.load(source).get("tls")
if not isinstance(tls, dict):
    sys.exit("setup.sh: expected a [tls] section")
for key in ("hostname", "contact"):
    value = tls.get(key)
    if not isinstance(value, str) or not value.strip():
        sys.exit(f"setup.sh: supply your own tls.{key}")
    domain = value.rsplit("@", 1)[-1].strip().lower().rstrip(".")
    if domain == "example.org" or domain.endswith(".example.org"):
        sys.exit(f"setup.sh: replace the example tls.{key}")
PY
if [ "$target" = --check-config ]; then
    echo "Relay config parsed and example fields replaced. No server contacted."
    exit 0
fi

if [ -z "$binary" ]; then
    echo "Building iroh-relay $version with the server feature (about 30 s)..."
    export PATH=$HOME/.cargo/bin:$PATH
    cargo install iroh-relay --version "$version" --features server --locked --root "$work/root" --quiet
    binary=$work/root/bin/iroh-relay
fi
"$binary" --version | grep -q " $version\$" || { echo "setup.sh: $binary isn't iroh-relay $version" >&2; exit 1; }

cp "$binary" "$work/payload/iroh-relay"
(cd "$work/payload" && sha256sum iroh-relay > iroh-relay.sha256)
cp "$here/iroh-relay.service" "$here/journald.conf" "$here/remote.sh" "$work/payload/"
cp "$here/relay-budget.sh" "$here/relay-budget.service" "$here/relay-budget.timer" "$work/payload/"
echo "iroh-relay $version, sha256 $(cut -d' ' -f1 "$work/payload/iroh-relay.sha256")"

ssh "$target" 'rm -rf homefellow-relay-setup && mkdir -p homefellow-relay-setup'
scp -q "$work/payload/"* "$target:homefellow-relay-setup/"
# sudo may ask for the admin's password, hence the terminal. As root it just runs.
ssh -t "$target" 'sudo bash homefellow-relay-setup/remote.sh && rm -rf homefellow-relay-setup'
