# Running an optional wake relay

The [relay](README.md) can request a background refresh on a configured
Apple device. The phone fetches changes from its mailbox. A household can
sync without push. Hosting a mailbox does not grant permission to send
pushes to another publisher’s app.

## Local check

Use the repository Rust toolchain, Bash, Python 3, OpenSSL, Node 24 and
npm. The [Worker helper](../../scripts/lib/worker-deploy.sh) checks the
required tool versions.

```sh
rustup target add wasm32-unknown-unknown
cargo install worker-build --version 0.8.7 --locked
npm install --prefix "$HOME/.local/homefellow-worker" wrangler@4.158.0
export PATH="$HOME/.local/homefellow-worker/node_modules/.bin:$PATH"
services/wake/check.sh
```

The tests use a temporary key and local substitutes for Apple services.
They check the deployment build separately from the test build. No Apple
account or live push endpoint is required.

## Operator prerequisites

Use an isolated account and domain with support for Workers and SQLite
Durable Objects. Review the [configuration](wrangler.toml) and
[deployment wrapper](deploy.sh) before selecting any target. Render a
configuration for your own account, Worker, domain and rate limits. Check
the `SHARD`, `LIMIT` and `TALLY` bindings, migrations, analytics destination,
retry limits and registration caps. Keep invocation logs and traces off.
Never deploy a build with test hooks.

For a build you distribute, match the app identifier, team, allowed
APNs topic, signing profile, push entitlement and APNs environment. Provision
`APNS_KEY`, `APNS_KEY_ID` and `APNS_TEAM_ID` as service secrets. Keep
credentials out of source, build output and reports. A relay origin must
match the configured client and the [mailbox](../mailbox/DEPLOY.md).
Keep development and production topics separate.

## Check an isolated installation

Verify registration on an authorized physical test phone. With the app
in the background, make a fictional edit on a second device, then check
that a mailbox round brings it across. Distinguish APNs acceptance from a
completed sync. Repeat without push and check foreground catch-up.
Check registration renewal, invalid topics and retry behavior. Ensure no
push token, wake address or full request URL appears in logs. The local
tests cannot establish live delivery or platform scheduling.
