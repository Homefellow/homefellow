#!/bin/sh
# The add-on's start, as root only long enough to get ready (docs/home-node.md, "Home Assistant"). The first time:
# a master key in the add-on's private /data, and node.toml in its config folder (the console's token is printed
# once, in this first log). Every time: the console's address as the add-on's options say, everything the hub
# keeps made its own user's, and then the hub, run as that user (never root).
set -eu

user=homefellow
key=/data/master.key
data=/data/hub
config=/config/node.toml
options=/data/options.json

# An add-on option, or the default when it isn't set.
option() {
    jq -r "$1" "$options" 2>/dev/null || echo "$2"
}

# Makes a folder, and everything already in it, the hub's user's (an add-on from before 0.2.0 kept them as root's).
make_hubs() {
    install -d -m 0700 -o "$user" -g "$user" "$1"
    find "$1" \( ! -user "$user" -o ! -group "$user" \) -exec chown -h "$user:$user" {} +
}

# Sets node.toml's [ops] bind, keeping everything else (and the file's owner and mode) as it is.
console_bind() {
    tmp="$(mktemp)"
    awk -v bind="bind = \"$1\"" '
        /^[[:space:]]*\[/ {
            ops = ($0 ~ /^[[:space:]]*\[ops\][[:space:]]*(#.*)?$/)
            print
            if (ops) { print bind; seen = 1 }
            next
        }
        ops && /^[[:space:]]*bind[[:space:]]*=/ { next }
        { print }
        END { if (!seen) { print ""; print "[ops]"; print bind } }
    ' "$config" > "$tmp"
    cat "$tmp" > "$config"
    rm -f "$tmp"
}

# Where node.toml's [backup] dir says snapshots go, if it says.
backup_dir() {
    awk '
        /^[[:space:]]*\[/ { backup = ($0 ~ /^[[:space:]]*\[backup\][[:space:]]*(#.*)?$/); next }
        backup && /^[[:space:]]*dir[[:space:]]*=/ {
            if (match($0, /"[^"]*"/)) { print substr($0, RSTART + 1, RLENGTH - 2); exit }
        }
    ' "$config"
}

if [ "$(option '.expose_console_lan // false' false)" = "true" ]; then
    ops_bind=0.0.0.0:7420
    echo "The console is open to the network on port 7420 (expose_console_lan is on); its token is its password."
else
    ops_bind=127.0.0.1:7420
    echo "The console is closed to the network (turn expose_console_lan on to join or check on the hub)."
fi

if [ ! -f "$key" ]; then
    homefellow-node gen-master-key "$key"
fi
if [ ! -f "$config" ]; then
    name="$(option '.device_name // "Home hub"' 'Home hub')"
    homefellow-node init --data-dir "$data" --config "$config" --name "$name" \
        --ops-bind "$ops_bind" --mailbox-bind 0.0.0.0:7421
fi
console_bind "$ops_bind"

# The hub's own: its data folder, its master key and its configuration (the File editor, as root, still opens it).
make_hubs "$data"
chown "$user:$user" "$key" "$config"
chmod 0400 "$key"
chmod 0600 "$config"
# A vault on Home Assistant's share ([backup] dir = "/share/homefellow-backups") is the hub's to write too.
vault="$(backup_dir)"
case "$vault" in
    /share/?*) make_hubs "$vault" ;;
    *) ;;
esac

export HOMEFELLOW_NODE_MASTER_KEY_FILE="$key"
export HOME="$data"
# The hub, as its own user: no root, no capabilities, nothing gained through exec.
exec setpriv --reuid="$user" --regid="$user" --init-groups \
    --inh-caps=-all --bounding-set=-all --no-new-privs -- homefellow-node run --config "$config"
