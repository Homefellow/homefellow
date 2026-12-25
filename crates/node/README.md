# homefellow-node (`crates/node/`)

The always-on home hub: one more household device — never a grown-up's — running the same core as every phone, as
the household's home hub (`limits::Role::Node`: it reads everything and writes only what a grown-up lets it).
It keeps a full copy, answers other devices' copy requests and wanted files the moment they're asked, keeps a
vault of sealed backups, can host the blind mailbox in process, and serves a small local console. Optionally it
bridges the family's Immich to family screens (signed requests, sealed answers), reads calendar feeds into the
household, and offers a scoped REST API, signed webhooks and a local MCP server. Operator guide:
[docs/home-node.md](../../docs/home-node.md).

## Modules

- `src/keystore.rs` — `EncryptedFileKeyStore`: the core's `KeyStore` as one file per item, sealed with
  XChaCha20-Poly1305 under a master key from `HOMEFELLOW_NODE_MASTER_KEY_FILE` or the systemd credential
  `master_key`. Plain files only with `--dev-file-keys`.
- `src/config.rs` — `node.toml`.
- `src/member.rs` — opening the device, the counted mailbox, joining with an invite as the household's home hub
  (`Device::join_as_node`), taking the role for a hub joined by an earlier build (`adopt_node_role`), refusing and
  wiping a grown-up's admission, and the data folder's lock.
- `src/pairing.rs` — the new device's half of side-by-side joining over `homefellow-near` (`Device::join_near_node`),
  and the code as a QR.
- `src/supervisor.rs` — the loop: sync (which answers copies and wanted files), fetch files, back up, backoff,
  console requests, `NodeHealth`, SIGTERM/SIGINT.
- `src/backup.rs` — the vault: snapshots sealed to the recovery code, manifest, verify, restore, retention, hook.
- `src/mailbox.rs` — the embedded mailbox (feature `embedded-mailbox`, on by default).
- `src/ops.rs` — the console: routes, token hashing, and page (with each connector's health).
- `src/http.rs` — the small HTTP server the console and the API share, and the connectors' blocking client.
- `src/context.rs` — `HubContext`: a read-only connection to the household, its keys and member list, its today,
  and `on_device` for writes (run on the loop's thread through `Store::save`).
- [`homefellow_protocol::hub_auth`](../protocol/src/hub_auth.rs) — the hub's half of `homefellow_protocol::hub` (the wire format it shares with every device's
  client, `Device::hub_photo_albums` and the rest): checking requests signed under `homefellow/v1/hub-request` with
  the hub's id against the member list, nonces, and sealing answers under the household key
  (`homefellow/v1/hub-response`); `sign_hub_request` / `unseal_hub_response` re-exported for the tests.
- `src/connectors/immich.rs` — the Immich bridge: albums, manifest, bounded picture cache (trimming only its own
  `<asset id>.<size>` files), originals on demand.
- `src/connectors/ics.rs`, `src/connectors/caldav.rs` — RFC 5545 reading and repeats, within one budget of work
  per feed and the poller's stop flag (`ics::Work`); `.ics` and CalDAV fetching and the poller that writes
  calendar readings into the household.
- `src/api/` — the hub's API: token hashing and scopes (`mod.rs`), sealed photos (`photos.rs`), the REST API
  (`rest.rs`) and the MCP server over `LOOKUPS` (`mcp.rs`: `address_book` only with `read:contacts`, and nothing
  private, through `Store::lookup_without_private`).
- `src/webhooks.rs` — what's new after each tick, as HMAC-SHA256-signed JSON deliveries with retries.
- `src/main.rs` — the `homefellow-node` command.

## Testing

```sh
cargo test -p homefellow-node
```

`tests/household.rs` runs a grown-up's phone, the hub and a third device against a real mailbox over HTTP in
process: joining by invite, answering a copy request and healing a photo while the phone is away, writing,
verifying and restoring a backup, refusing a grown-up's invite, backoff, the running loop and its console, and
the embedded mailbox refusing a second household.
`tests/side_by_side.rs` joins side by side over a real iroh channel on loopback. `tests/cli.rs` runs the
`homefellow-node` binary: setting up, its refusals, and running until SIGTERM. `tests/photos.rs` runs the Immich
bridge against a stand-in Immich: sealed albums, feed and pictures for a member; removed devices, replays,
mailbox-signed, other-hub and stale requests refused. `tests/calendars.rs` serves `.ics` and CalDAV feeds and
checks their events reach a second phone through the hub, with identical polls writing nothing, and nothing
written (by feed or REST API) once a grown-up says the hub isn't the home hub.
`tests/api.rs` covers the REST API's scopes and guardrails (`[writes]` and a grown-up's `node_write_*`), its writes
reaching a phone, MCP (its scopes and leaving out what's private), and signed webhooks. `tests/hub_client.rs` drives the core's hub client
(`Device::hub_photo_albums`, `hub_photo_feed`, `hub_photo_asset`) against the running hub and a stand-in Immich,
then picks a photo as an `immich:` pick with its thumbnail as the proof.

Packaging lives in [`services/node/`](../../services/node/).
