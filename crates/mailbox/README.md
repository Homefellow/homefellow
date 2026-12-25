# homefellow-mailbox

The mailbox ([The exact formats](../../docs/formats.md), sections 9 to 11 and 14 to 18): it holds sealed bundles
and files it can't read until every device has them, keeps each household's member list, takes membership
changes one at a time, hands back what a device hasn't seen, holds copies of the household on their way from one
device to another, and rings the other devices' wake addresses when something comes. It builds on `homefellow-protocol` and applies every membership change with the protocol
crate's own `MemberList::apply`, so a device that checks the list always agrees with the mailbox.

| Part | What it is |
|---|---|
| `rules` | The rules, each over one transaction, public so another host can run them (the Cloudflare Worker); the queue's in `rules/queue.rs`, copies and files wanted in `rules/copies.rs` |
| `wire` | How a request is read from HTTP and answered: paths, parsing, statuses. Shared with the Worker |
| `Storage`, `Tx` | One transaction per request, a few plain operations inside it |
| `MemoryStorage` | In memory, for tests: a transaction works on a copy |
| `SqliteStorage` | One SQLite file (WAL, full sync) |
| `MailboxService` | The rules over a storage, implementing the protocol crate's `Mailbox` trait in process; `tidy_round` tidies every household a few at a time |
| `Ringer`, `RelayRinger`, `NoRing` | What rings wake addresses once a request is kept: through `homefellow-wake-client`'s `ring` on a thread of its own, or not at all |
| `http::Server` | The same service over plain HTTP: a small reader of its own over `TcpListener`, a thread per connection up to a limit |
| `homefellow-mailbox` | The server as a program |

The HTTP client is its own crate, [`homefellow-mailbox-client`](../mailbox-client). The same rules run on
Cloudflare, over a Durable Object's storage: [the mailbox Worker](../../services/mailbox/README.md).

The `server` feature, on by default, brings in SQLite (`SqliteStorage`), the HTTP server and the program.
Without it the crate is the rules, the wire and `MemoryStorage`, and builds for WebAssembly.

## Running the server

```sh
cargo run --release -p homefellow-mailbox -- 127.0.0.1:8080 /path/to/mailbox.db [/path/to/config.json]
```

The first argument is the address to listen on, the second the database file (made if it doesn't exist, and
brought up to date if an earlier build made it), the third, if given, the `Config` as JSON: any field left out
takes its default, so `{"limit_ms": null}` is a family's own mailbox that keeps everything, and
`{"wake_relays": ["https://wake.example"]}` turns waking on. The server tidies every household a few hundred at a
time each minute, besides when their devices ask, and rings wake addresses on a thread of its own.
Plain HTTP, for a private network: there is no TLS. It logs one line per request to standard error: the path,
the status and the milliseconds taken. It never logs a body, a header or an address.

The server never sizes anything from what a client claims. It reads a request's head up to 16 KB, and reads a
body only once the method (`POST`), the path and a `Content-Length` within that path's limit are known (only
storing a file may be large: `wire::body_limit`); anything else is
refused before the body. Every socket has read and write timeouts (10 s) and a deadline for the whole request
(30 s); one request per connection (`Connection: close`); at most 64 connections at once, more are closed at
once. The rate limits count by the peer's address, so behind a proxy every caller is one source.

## How a request is handled

Every request is a `POST` of the request's JSON to its path. Requests are taken one at a time, so two membership
changes, or two bundles, can never interleave. Every authenticated request runs in two transactions under one
lock:

1. **Who is asking.** The household exists, the device is on its list and not removed, the signature over the
   method, path, time, nonce and body checks (`RequestAuth::verify`), the time is within five minutes of the
   mailbox's clock, and the nonce hasn't been seen from this device within the window. The nonce is kept even
   if the request is then refused, so a refused request can't be replayed either. The window's lower edge is
   also measured from the latest time the device was heard, which only rises, and nonces are let go only past
   that edge, so a step back of the mailbox's clock can't readmit a captured request. At most 4,096 are kept per
   device; when full, the device is told `too_many_tries` with when the oldest leaves the window.
2. **What it asks.** A bounded step of tidying the household (below), then everything the request changes, in
   one transaction, or nothing. Once it's kept, the wake addresses it noted are handed to the ringer.

The mailbox stamps each numbered item with its clock, never earlier than the last stamp, so stamps rise with
numbers. A used invite's package is kept until the device that joined on it makes its first signed request, or
the invite expires, so a join whose answer was lost can be asked again.

## The queue

What it keeps, and for how long (formats section 14):

| Kept | How long |
|---|---|
| A bundle | Until every device that belongs has said it stored it, plus `grace_ms` (3 days); never past `limit_ms` (30 days from arrival), by `QueueSettings::may_drop` |
| A file | The same, where a device holds a file once it has fetched or stored it |
| Membership changes, the member list, sealed keys | Always |
| A copy left with an invite | Until the device that joined with it says how far it has stored, the invite is used without it (not yet whole), is cancelled, or is a day old |
| A copy asked for, and its answer | Until the asking device, having fetched the answer's last part, says how far it has stored, or `want_ttl_ms` (a day) from asking |
| Positions, wake addresses | While the device belongs |

- **A device that has never said how far it has stored holds back what comes after its start,** the limit
  included; what came at or before it goes as usual. A device from before the queue never says, so its household
  keeps everything from that device's join on; a household adding a device every few weeks still drops older
  items. A bundle's limit counts from its arrival or, if later, from when every device that belonged at its
  number had first said; a file's from when every device belonging had; neither restarts. A device joining starts at its invite's copy's position (or its join's number), a recovering
  one at its admission's number, the first at 1; a removed device's position stops counting.
- **When everyone has stored a number** is noted as the lowest position rises, in hour-wide marks (an item may
  wait up to an hour more than its grace, never less), and taken back above a device that joins from an older
  copy.
- **While a copy waits** (an invite's, or an answer), nothing numbered after its position goes before the limit.
- **Tidying** is bounded: at most `tidy_batch` (64) bundles, in number order, and 64 files, from where the last
  step stopped, per step; one step per signed request at most every `tidy_every_ms` (10 minutes) unless the last
  had more to do, and in the server's rounds. Each step is part of a transaction, so stopped anywhere it leaves
  the household as before or after it, and the bytes it drops come off what the household counts against its
  limit in the same step. `held_after` is the number of the last bundle dropped; collecting after a number below
  it is refused `too_far_behind`. Numbers never restart.
- **Copies** come in parts in order, at most 1 MB each, `max_copy_bytes` (64 MB) and `max_copy_parts` (4,096) a
  copy, `max_waiting_copies` (8) waiting per household, all counted against the household's limit. The mailbox
  reads the copy's header (it isn't sealed) from its first part, which must hold all of it: it must be signed by the device
  leaving it, a device that belongs, and sealed to the invite it's left with or to the device that asked. It
  keeps the header's position. Only the device that joined with the invite fetches an invite's copy, only the
  asking device an answer; anyone else is answered as if there were none.
- **Wake addresses** are kept only if `homefellow_wake_client::check_wake_address` accepts them against
  `wake_relays` (empty: none). A rule that stores a bundle, a membership change, a copy request or its answer, or
  a wanted file notes the other devices' addresses; they're rung once each, after the transaction is kept.
- **Databases from before** are brought up to date when opened (`PRAGMA user_version`), each step one
  transaction: three columns on `file`, with each file's size worked out from its stored bytes, and the queue's
  tables. `tests/migration.rs` opens one main's build made.

## Requests and their refusals

Refusals are the protocol crate's `MailboxError`, as JSON (`{"error": "stale_key", "current": 2}`). Every
authenticated request can also be refused with `unknown_household`, `not_a_member` (not on the list, or
removed), `bad_signature`, `stale_request` (outside the window, or a replay; carries the mailbox's time), or
`bad_request` (a body or header that doesn't follow the format). Any request can get `transport` if the
mailbox's storage fails; nothing was changed and it is safe to retry. A path the mailbox doesn't know is refused
`unknown_request`, naming it (`{"error": "unknown_request", "path": "/v1/..."}`, 404): only that refusal tells a
device the mailbox is an older one.

| Request | Path | Authenticated | Refusals of its own |
|---|---|---|---|
| Start a household | `/v1/start` | no (self-signed) | `bad_signature`, `already_exists`, `full` (the mailbox holds as many households as it may), `too_many_tries` (too many starts from this address) |
| Join, with a ticket | `/v1/join` | no (self-signed) | `bad_signature`, `unknown_household`, `ticket_used` (another device, or after the joined device's first signed request or the invite's expiry), `unknown_ticket` (none, or cancelled by a removal), `expired`, `full` (as many devices as may belong), `already_exists` (the device is already on the list). The same join again, by the same device with the same keys, gets the same package. |
| Leave an invite | `/v1/invite` | yes | `child_device` (sender or signer), `stale_list`, `expired`, `bad_request` (expires more than a day away; empty package), `ticket_used`, `already_exists`, `too_large` (package), `full` (too many waiting) |
| Remove a device | `/v1/remove` | yes | `child_device`, `stale_list`, `bad_request` (doesn't match the list: wrong key number, missing or extra sealed keys, recovery key missing or extra) |
| Read the member list | `/v1/members` | yes | |
| Collect my sealed keys | `/v1/keys` | yes | |
| Send a bundle | `/v1/send` | yes | `too_large`, `bad_signature` (the bundle's own), `different_bundle` (other bytes under numbers already stored), `stale_key` (sealed with an older key: collect the new key, seal again), `numbers_dont_carry_on` (a gap or overlap; says the last entry number stored for this device, 0 if none, so it sends only what's missing), `bad_request` (another device's bundle; a key number the household doesn't have), `full` |
| Collect after a number | `/v1/collect` | yes | `too_far_behind` (with `held_after` and the household's `last` number) |
| Store a file | `/v1/file/put` | yes | `too_large`, `bad_request` (empty; unknown key number), `stale_key`, `full` |
| Fetch a file | `/v1/file/get` | yes | `not_found` |
| Set how to wake me | `/v1/wake` | yes | `bad_request` (another device; not `https://`; not at a relay in `wake_relays`, or a private host), `too_large` (over 512 bytes). Empty clears it. |
| Say how far I've stored | `/v1/ack` | yes | `bad_request` (past the household's latest number) |
| Read who belongs after a number | `/v1/membership` | yes | never `too_far_behind` |
| Leave an invite's copy | `/v1/copy/invite/put` | yes | `unknown_ticket` (no such invite, or not left by this device), `ticket_used`, `expired`, `already_exists` (a different part under an index stored), `bad_request` (out of order; after the last; a header that doesn't check out or isn't sealed with the invite), `bad_signature` (the header's), `too_large`, `full` (room, or copies waiting) |
| Fetch my invite's copy | `/v1/copy/invite/get` | yes | `not_found` (none, not whole, not this device's) |
| Say a copy is wanted | `/v1/copy/want` | yes | `bad_request` (`gaps` not pairs in order, from 1, apart, at most 256). Asked again while it waits unanswered: the same request, its gaps replaced |
| What's wanted | `/v1/wanted` | yes | |
| Leave a wanted copy | `/v1/copy/answer` | yes | `expired` (gone, or never was), `already_exists` (another answer is whole), `bad_request` (one's own request; as for an invite's copy, sealed to the asking device), `bad_signature`, `too_large`, `full` |
| Fetch the answer | `/v1/copy/get` | yes | `not_found` (no answer whole yet), `expired` (gone, or not this device's) |
| Say a file is wanted | `/v1/file/want` | yes | `full` (as many wanted as may be) |
| Cancel an invite | `/v1/invite/cancel` | yes | `not_found` (not this device's, used, or gone) |
| Set or change recovery | `/v1/recovery/set` | yes | `child_device`, `stale_list`, `already_exists` (the ticket is another household's), `bad_request` (not exactly every household key so far). Never refused for room, like a removal. |
| Which household a recovery ticket is for | `/v1/recovery/lookup` | no | `unknown_household`, `too_many_tries` (too many attempts from this address) |
| Use recovery | `/v1/recovery/use` | no (self-signed, and signed by the recovery key) | `bad_signature`, `unknown_household` (no recovery for that ticket), `stale_list`, `full` (as many devices as may belong), `too_many_tries` |

Sending the same bundle again (the same bytes, by `Bundle::fingerprint`) returns the number it got the first
time and stores nothing; sealing the same entries again makes a different bundle, so a device resends the bytes
it sent. Any authenticated request may also get `too_many_tries` if its device has made more requests within
the window than the nonce store holds.

HTTP statuses: `bad_request` 400, `bad_signature` 401, `not_a_member` and `child_device` 403, the unknowns and
`not_found` and `unknown_request` 404, `too_far_behind` 410, `stale_request`, `stale_key`, `stale_list`, `already_exists`, `numbers_dont_carry_on` and
`different_bundle` 409, `ticket_used` and `expired` 410, `too_large` 413, `too_many_tries` 429, `full` 507,
`transport` 503. The client reads the refusal from the body, not the status. Collecting returns bundles and membership changes (`started`, `joined`,
`removed`, `recovery_set`) in the household's one count, a page at a time (`more` says to ask again).

## Limits

`Config` holds them, each with a default: a bundle 256 KB (never more), a file 16 MB, a household 2 GB, a
request's time five minutes either way (never more), 4,096 nonces per device, a welcome package 256 KB,
16 waiting invites, 32 devices belonging at once and 1,024 ever per household, 10,000 households, 10 starts an
hour from one address, a wake address 512 bytes, a page of 500 items or about 4 MB, 10 recovery attempts a minute
from one address (10,000 addresses tracked per limit), the HTTP limits above, and the queue's: a grace period of
3 days, a limit of 30 days (`null`: keep everything), 64 bundles and 64 files a step of tidying at most every 10
minutes, a copy 64 MB in 4,096 parts, 8 copies waiting, requests and wanted files kept a day, 256 files wanted,
and no wake relays.

## Tests

`cargo test -p homefellow-mailbox`. No model and no network beyond 127.0.0.1.

- `tests/conformance.rs`: every request with its success and each refusal, written against the `Mailbox`
  trait and run four ways: in process over memory, in process over SQLite, through the HTTP client against a
  server on 127.0.0.1, and through the same client against the Cloudflare Worker under `wrangler dev` (marked
  `#[ignore]`; `services/mailbox/check.sh` runs them). Also: two membership requests on one version (exactly one succeeds), many devices
  sending at once from threads, a removal in the middle, and a device's own list agreeing with the mailbox's
  (`check_same`).
- `tests/queue.rs`: the queue, the same four ways: every new request and rule (positions; nothing dropped before
  every device has said; the grace period; two devices, one never back, bundles going at the limit; a device
  back at day 29 and at day 31; keep-everything; pruning a step at a time; a household at its limit freed by
  pruning; a removed device's position; invites' copies, fetched only by the device that joined, gone with their
  invite, holding back what the joiner needs; copies on request, two answers racing, expiry, a removed device's
  request; the header checks and limits; files held and wanted) and, in process, rings to every other device
  once per stored item. Every clock is the test's own.
- `tests/joining_later.rs` exercises joining, choosing a person after recovery and
  forgetting a household using the in-process mailbox. Run
  `cargo test --locked -p homefellow-mailbox --test joining_later`.
- `tests/core_flows.rs`: the core's own devices against the plain server over HTTP, the flows of the core's
  simulated copies: joining by the invite's copy after the history went, joining with no copy and waiting, a
  month in a drawer, a file gone and stored again.
- `tests/migration.rs`: a database main's build made (`tests/fixtures/main-before-queue.db`, made by
  `tests/fixtures/make_main_household.rs` run against main) opens, migrates and carries on; the Worker's the same
  under check.sh.
- `tests/server.rs`: a restart on the same file loses and renumbers nothing; a failure injected at each write
  inside each request, as an error and as a panic, leaves every table as it was, a step of pruning included;
  hostile HTTP gets typed refusals and the server stays up.
- `tests/review.rs`: the first review's probes as regression tests (a huge claimed length, silent and trickling
  connections, a replay after the clock steps back, a device corrected after running ahead, a lost send answer,
  a different bundle under stored numbers, a lost join answer, recovery changes in a full household, household
  caps) and the caps and limits it found untested; those over the `Mailbox` trait run the same four ways.
- `tests/wrangler.rs`: only against the Worker (ignored unless `services/mailbox/check.sh` runs it): hostile HTTP,
  oversized bodies, a write failed on purpose at each point in a request, a 15 MB file, HTTPS, and the second
  review's probes.
- `tests/deploy_build.rs`: only against the deploy build (`services/mailbox/check.sh`): nothing stored by requests that
  don't check out, the real clock, test headers ignored, starts limited by address.
