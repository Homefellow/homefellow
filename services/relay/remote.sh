#!/usr/bin/env bash
# Runs on the relay machine as root, through sudo, from the folder setup.sh copied over (services/relay/README.md).
# Idempotent: rerunning updates the binary and config and leaves everything else as it is.
set -euo pipefail
cd "$(dirname "$0")"

say() { printf '\n== %s\n' "$*"; }

say "Swap: 1 GB, room to spare when a small droplet runs short of memory"
if ! swapon --show=NAME --noheadings | grep -qx /swapfile; then
    if [ ! -f /swapfile ]; then
        fallocate -l 1G /swapfile
        chmod 600 /swapfile
        mkswap /swapfile >/dev/null
    fi
    swapon /swapfile
fi
grep -q '^/swapfile ' /etc/fstab || echo '/swapfile none swap sw 0 0' >> /etc/fstab
sysctl -q -w vm.swappiness=10
echo 'vm.swappiness=10' > /etc/sysctl.d/90-homefellow-relay.conf

say "Security updates, installed automatically"
export DEBIAN_FRONTEND=noninteractive
dpkg -s unattended-upgrades >/dev/null 2>&1 || { apt-get update -q; apt-get install -y -q unattended-upgrades; }
cat > /etc/apt/apt.conf.d/20auto-upgrades <<'CONF'
APT::Periodic::Update-Package-Lists "1";
APT::Periodic::Unattended-Upgrade "1";
APT::Periodic::AutocleanInterval "7";
CONF
systemctl enable --now unattended-upgrades >/dev/null 2>&1 || true

say "Logs: none kept"
# rsyslog would copy the journal into /var/log/{syslog,auth,kern,ufw}.log, so it's turned off and
# those copies removed. The journal drops every message (journald.conf). journald reads drop-ins
# from /etc/systemd/journald.conf.d (services/relay/check-config.sh checks it does).
install -d -m 0755 /etc/systemd/journald.conf.d
install -o root -g root -m 0644 journald.conf /etc/systemd/journald.conf.d/homefellow-relay.conf
# Before 2026-11-06 it went to /etc/systemd/system/journald.conf.d, which journald never reads.
rm -f /etc/systemd/system/journald.conf.d/homefellow-relay.conf
rmdir /etc/systemd/system/journald.conf.d 2>/dev/null || true
if systemctl list-unit-files rsyslog.service >/dev/null 2>&1 && systemctl is-enabled rsyslog >/dev/null 2>&1; then
    systemctl disable --now rsyslog >/dev/null 2>&1 || true
fi
systemctl mask rsyslog >/dev/null 2>&1 || true
rm -f /var/log/syslog* /var/log/auth.log* /var/log/kern.log* /var/log/ufw.log* /var/log/messages*
systemctl restart systemd-journald
rm -rf /var/log/journal/* /run/log/journal/*
# Login records (wtmp, btmp, lastlog) hold the address of every login and failed attempt. sshd and
# login write them only if the files exist, and logrotate (missingok) doesn't make them, so they're
# removed and systemd-tmpfiles is told not to make them again at boot. pam_lastlog, which would
# make lastlog for console logins, is turned off.
sed -E '\#^f /var/log/(wtmp|btmp|lastlog) #d' /usr/lib/tmpfiles.d/var.conf > /etc/tmpfiles.d/var.conf
sed -i -E 's/^(session[[:space:]]+optional[[:space:]]+pam_lastlog\.so)/# Homefellow relay: no login records. \1/' /etc/pam.d/login
rm -f /var/log/wtmp* /var/log/btmp* /var/log/lastlog*
# sysstat's activity history isn't needed, and cloud-init's logs are from the machine's first boot.
systemctl disable --now sysstat >/dev/null 2>&1 || true
rm -rf /var/log/sysstat /var/log/cloud-init.log /var/log/cloud-init-output.log

say "The iroh-relay user and folders"
id iroh-relay >/dev/null 2>&1 || useradd --system --home-dir /var/lib/iroh-relay --shell /usr/sbin/nologin iroh-relay
install -d -o iroh-relay -g iroh-relay -m 0750 /var/lib/iroh-relay /var/lib/iroh-relay/certs
install -d -o root -g iroh-relay -m 0750 /etc/iroh-relay

say "The binary, checked against its checksum (keeping previous for rollback)"
want=$(cut -d' ' -f1 iroh-relay.sha256)
have=$(sha256sum iroh-relay | cut -d' ' -f1)
[ "$want" = "$have" ] || { echo "checksum mismatch: $have, expected $want" >&2; exit 1; }
had_prev=0
if [ -x /usr/local/bin/iroh-relay ]; then
    cp -p /usr/local/bin/iroh-relay /usr/local/bin/iroh-relay.prev.tmp
    mv /usr/local/bin/iroh-relay.prev.tmp /usr/local/bin/iroh-relay.prev
    had_prev=1
fi
install -o root -g root -m 0755 iroh-relay /usr/local/bin/iroh-relay.new
mv /usr/local/bin/iroh-relay.new /usr/local/bin/iroh-relay
install -o root -g root -m 0644 iroh-relay.sha256 /etc/iroh-relay/iroh-relay.sha256
/usr/local/bin/iroh-relay --version

say "Config and service"
if [ -f /etc/iroh-relay/iroh-relay.toml ]; then
    cp -p /etc/iroh-relay/iroh-relay.toml /etc/iroh-relay/iroh-relay.toml.prev
fi
install -o root -g iroh-relay -m 0640 iroh-relay.toml /etc/iroh-relay/iroh-relay.toml
install -o root -g root -m 0644 iroh-relay.service /etc/systemd/system/iroh-relay.service

say "Transfer budget: the relay stops once the month's transfer passes it"
# relay-budget.sh sets the budget. Its state, this month's total, is kept across reruns.
install -o root -g root -m 0755 relay-budget.sh /usr/local/sbin/relay-budget
install -o root -g root -m 0644 relay-budget.service /etc/systemd/system/relay-budget.service
install -o root -g root -m 0644 relay-budget.timer /etc/systemd/system/relay-budget.timer
systemctl daemon-reload

say "Firewall: SSH first, then the relay's ports, then deny the rest"
command -v ufw >/dev/null || apt-get install -y -q ufw
ufw allow 22/tcp comment 'SSH' >/dev/null
ufw allow 80/tcp comment 'iroh-relay captive portal' >/dev/null
ufw allow 443/tcp comment 'iroh-relay' >/dev/null
ufw allow 7842/udp comment 'iroh-relay QUIC address discovery' >/dev/null
# ufw would log every blocked packet with its address; the firewall still blocks them, quietly.
ufw logging off >/dev/null
ufw default deny incoming >/dev/null
ufw default allow outgoing >/dev/null
ufw --force enable >/dev/null
ufw status verbose | sed -n '1,20p'

say "Starting (or restarting) the relay"
systemctl enable iroh-relay >/dev/null 2>&1
systemctl restart iroh-relay
sleep 3
if ! systemctl is-active --quiet iroh-relay; then
    echo "ERROR: iroh-relay failed to stay active after restart!" >&2
    systemctl --no-pager --lines=20 status iroh-relay >&2 || true
    if [ "$had_prev" -eq 1 ] && [ -x /usr/local/bin/iroh-relay.prev ]; then
        echo "Rolling back to /usr/local/bin/iroh-relay.prev..." >&2
        cp -p /usr/local/bin/iroh-relay.prev /usr/local/bin/iroh-relay.rollback
        mv /usr/local/bin/iroh-relay.rollback /usr/local/bin/iroh-relay
        if [ -f /etc/iroh-relay/iroh-relay.toml.prev ]; then
            cp -p /etc/iroh-relay/iroh-relay.toml.prev /etc/iroh-relay/iroh-relay.toml
        fi
        systemctl restart iroh-relay || true
        echo "Rolled back to: $(/usr/local/bin/iroh-relay --version 2>/dev/null || true)" >&2
    fi
    exit 1
fi
# The budget is checked now, then every 5 minutes. Over budget, it stops the relay again at once.
systemctl enable --now relay-budget.timer >/dev/null 2>&1
systemctl start relay-budget.service
systemctl --no-pager --lines=15 status iroh-relay || true
relay-budget status
