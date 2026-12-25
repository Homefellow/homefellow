# Running a mailbox Worker

For local development start with [the mailbox tests](README.md).
For a server outside Cloudflare, see the [standalone mailbox](../../crates/mailbox/README.md)
or [home node](../../docs/home-node.md). An ordinary app checkout needs
no hosting account.

## Check it locally

Use the repository Rust toolchain, Bash, Python 3, Node 24, npm and
OpenSSL. The [Worker helper](../../scripts/lib/worker-deploy.sh) checks
the versions of Wrangler and worker-build.

```sh
rustup target add wasm32-unknown-unknown
cargo install worker-build --version 0.8.7 --locked
npm install --prefix "$HOME/.local/homefellow-worker" wrangler@4.158.0
export PATH="$HOME/.local/homefellow-worker/node_modules/.bin:$PATH"
services/mailbox/check.sh
```

The check uses temporary local storage, a test build with hooks and
a separate deployment build without them. It opens a copy of the
[synthetic migration fixture](fixtures/README.md) and exercises clients
over HTTP and HTTPS. Never put a real household in those fixtures.

## Configure an independent service

Use an account with Workers, SQLite Durable Objects and R2 support,
a hostname you control, and separate resources for testing. The mailbox
origin travels in invitations. Check it before creating a household.
Review plan limits, billing alerts and storage retention before use.

- Start from [the Worker configuration](wrangler.toml). Set a unique
  Worker name, account and custom domain in your own deployment configuration.
  Create a dedicated R2 bucket for `FILES`. Keep `HOUSEHOLD`, `INDEX`
  and their migration history consistent across upgrades. Check any
  analytics and optional wake bindings against the same environment.
- Review `MAILBOX_CONFIG` for household, file, device and queue limits.
  A slow peer may need a fresh copy after the retention limit. A queue
  cannot replace an independent backup.
- Configure the unsigned, signed and file upload rate limits. Check
  edge rules for start, join and recovery, including shared networks.
  Verify that logs and traces do not retain sensitive request data.
- The [deployment wrapper](deploy.sh) uses environment-specific defaults.
  Check the rendered destination, all bindings and host overrides in an
  isolated configuration. Keep account-specific settings and credentials
  out of Git. Deploy only a build without test hooks.

## Verify before accepting household data

Use an isolated test deployment and fictional devices. Check join,
two-way edits, file delivery, recovery, queue expiry and rejoining.
Verify TLS, address handling, rate limits, memory use during concurrent
file transfers and cleanup of interrupted uploads. Local emulation cannot
establish these platform limits. A file signature covers its complete
body, so account for the memory needed before the signature check.

Confirm how an operator handles retention, household closure, incident
response and restore. Expiring queue entries does not remove membership
records. Check the previous Worker against migrated storage before relying
on rollback. Reverting code does not restore the database or bucket.
