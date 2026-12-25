# Homefellow iroh Relay (`services/relay/`)

Deployment configuration, systemd hardening, zero-log journald drop-in, and monthly transfer budget guard for
Homefellow's fallback `iroh-relay` server (`https://relay.homefellow.org`), used by `crates/near` when two
devices pairing side by side cannot establish a direct QUIC connection (ADR 003).

## What the Relay Sees & Keeps

- **Zero plaintext:** All pairing traffic is end-to-end encrypted inside QUIC with ephemeral per-session iroh keys
  and a pre-hello HMAC-SHA256 knock. The relay forwards opaque bytes only.
- **Zero logs (`journald.conf`):** Installed to `/etc/systemd/journald.conf.d/homefellow-relay.conf` with
  `Storage=none` to disable journal storage. Check any other logging separately.

## Files

| File | Installed Path | Purpose |
|---|---|---|
| `iroh-relay.toml` | `/etc/iroh-relay/iroh-relay.toml` | Template for TLS and HTTP/HTTPS, with metrics on loopback only |
| `iroh-relay.service` | `/etc/systemd/system/iroh-relay.service` | Sandboxed systemd service unit for `iroh-relay` |
| `journald.conf` | `/etc/systemd/journald.conf.d/homefellow-relay.conf` | Disables persistent journal storage (`Storage=none`) |
| `relay-budget.sh` | `/usr/local/sbin/relay-budget` | Tracks monthly network transfer and stops the relay if the cap is reached |
| `relay-budget.service` / `.timer` | `/etc/systemd/system/` | Periodic systemd timer running `relay-budget` |
| `relay.pins` | — | Pinned upstream `iroh-relay` crate version |
| `setup.sh` / `remote.sh` | — | Idempotent Ubuntu 24.04 provisioning scripts |
| `check-config.sh` / `relay-budget-test.sh` | — | Offline verification suite (systemd unit analysis + budget accounting tests) |
| `check/` | — | Standalone Rust probe (`relay-check`) to verify a live relay end to end |

## Local Verification (No Server Required)

On Linux with Python 3.11+ and `systemd-analyze`, run

```sh
services/relay/check-config.sh
```

This verifies:
- `iroh-relay.service`, `relay-budget.service`, and `relay-budget.timer` pass `systemd-analyze verify` with zero
  warnings.
- `setup.sh` and `remote.sh` install every file to the exact paths referenced by the units.
- `relay-budget-test.sh` passes all synthetic transfer-accounting scenarios.
- `journald.conf` uses only valid `journald` keys and resolves to `Storage=none`.

## Running your own relay

Use a dedicated host. The journal configuration affects the entire host.
The [setup script](setup.sh) and [remote installer](remote.sh) change
system services and require administrative access. Check the operating
system, upstream version, binary digest, TLS hostname, DNS and transfer
budget for your destination.

Copy [the template](iroh-relay.toml) outside Git. Set `tls.hostname` to your
relay host and `tls.contact` to your certificate contact. The template uses
production Let's Encrypt. This local check reads the TOML and rejects unchanged
example fields. It cannot verify DNS, ownership, certificate delivery or the
rest of the server settings.

```sh
services/relay/setup.sh --check-config "$HOME/iroh-relay.toml"
```

To install, supply the destination and the same file explicitly with
`services/relay/setup.sh ADMIN@HOST --config "$HOME/iroh-relay.toml"`.
The live Rust probe also needs an explicit `--relay https://YOUR-HOST`.
Even its `local` command contacts that relay. Only the two test endpoints
run locally.

The installer saves the previous binary and configuration before an
update. Review rollback compatibility and verify service health on your
own origin. Check the monthly counter with `relay-budget status`.
The optional `RELAY_BUDGET_WARN_CMD` receives the threshold, month,
sent bytes and limit. A capped or unreachable relay can interrupt
pairing when a direct path is unavailable. Test that case on a
disposable installation without recording peer addresses.
