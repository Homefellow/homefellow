# The mailbox on Cloudflare

The [shared Rust mailbox](../../crates/mailbox/README.md) compiles to
WebAssembly. The Worker uses SQLite in Durable Objects and R2 storage.
See the [configuration and test guide](DEPLOY.md) for local verification,
deployment prerequisites and the limits of local testing.

| Part | What it is | File |
|---|---|---|
| The front Worker | Reads each request with the plain server's code, refuses what it can before reading a body, counts the rate limits, and hands the request to its household | `src/lib.rs` |
| `Household` | One Durable Object per household, found by the household's id. Runs the rules over its SQLite database, one request at a time; holds hibernatable `/v1/watch` WebSockets (`"ping"`/`"pong"` auto-response, contentless `"poke"` broadcasts); its write-gated alarm tidies the queue and sweeps R2 | `src/household.rs` |
| `DoTx` | The rules' storage (`homefellow_mailbox::Tx`) over that database, inside the object's own `transactionSync`. Uses `ON CONFLICT DO UPDATE` upserts and in-memory nonces for idempotent reads so idle polls write zero SQLite rows | `src/store.rs` |
| `Index` | Small Durable Objects for what can't belong to one household: the count of households, which household a recovery ticket is for, and each source's tries | `src/index.rs` |
| R2 | Files' bytes. The household's database keeps which files it has, their sizes and who holds them | bucket `FILES` |
| `fixtures/` | What main's build stored for one household before the queue, under `wrangler dev`: `check.sh` opens it with this build | |
| The context | The mailbox's time and limits for one request: each part reads its own clock and configuration | `src/context.rs` |
| The memory budget | How much request bodies may take in one isolate at once | `src/budget.rs` |
| Service metrics | Anonymous aggregate counters written to Workers Analytics Engine (`METRICS` binding): once-per-UTC-day/ISO-week/month/year active household pulses (coarse device bucket, shared-device/recovery flags, whole-MB rounded storage, and `YYYY-MM` cohort month on monthly pulses only), endpoint & watch-connect counters, typed HTTP refusal counts, and aggregate byte totals. Zero household IDs, device IDs, IPs, or content | `src/metrics.rs` |
| `check.sh` | Every test that needs `wrangler dev`, on the test build and on the deploy build. Keeps failure logs without collecting a local request trace. | |
| `wrangler.local.toml` | The configuration `check.sh` runs the test build with. A deploy with it fails | |
| `wrangler.toml` | The deploy configuration: explicit limits, placeholders for the account and the address | |

## One set of rules

The rules in `crates/mailbox/src/rules/` run on Cloudflare exactly as they run in process and behind the
plain server. Nothing is ported. What made that possible:

| Needed | Done |
|---|---|
| The rules are synchronous, over a transaction | A Durable Object's SQL is synchronous (`ctx.storage.sql.exec`), and `ctx.storage.transactionSync(fn)` runs `fn` in a transaction that rolls back if `fn` throws. `store::transact` calls it with a Rust closure (wasm-bindgen's scoped closures, so no `unsafe`); a refusal throws, so nothing the refused rule wrote is kept. |
| No SQLite library in WebAssembly | `crates/mailbox` has a `server` feature (on by default) for `rusqlite` and the HTTP server. The Worker builds it without. |
| Random bytes | The protocol crate draws through `getrandom` 0.2, which needs its `js` feature on `wasm32-unknown-unknown`. The Worker turns it on. The rules themselves never draw any. |
| The clock | The rules take "now" from the request's context: in a deployed build, each object reads the platform's `Date.now()` itself. |
| Reading requests the same way | `homefellow_mailbox::wire` (paths, parsing a body and its headers, statuses, writing a refusal) is used by the plain server and the Worker alike. |
| The same rate limits | `homefellow_mailbox::rate_step` is the one window rule, used in process and by the `Index` objects. |

Two Sams' requests can't interleave: a Durable Object runs one thing at a time, and the household object also
holds a lock across anything it awaits (an R2 upload, a call to an index), as the plain server holds one lock
per request.

Sending a bundle, for example: the front Worker reads `/v1/send`, sees the household `7f3a…`, and hands the
request to that household's object. The object runs `rules::authenticate` in one transaction (the nonce is kept
even if the request is then refused, as on the plain server), and `rules::tidy` then `rules::send_bundle` in a
second. All are the same functions the plain server calls.

### What lives outside one household

| Piece | Where | Why there | Kept until |
|---|---|---|---|
| How many households there are, for the cap | The `Index` object `households` | Touched only by a start that has passed the rules' checks, once in a household's life, after the source's own rate limit. A Durable Object takes about 1,000 requests a second, so one is no bottleneck here. | always (a household's deletion is waiting: DEPLOY.md) |
| Which household a recovery ticket is for | One `Index` object per ticket, `ticket:<hash>` | Found with no household named. One per ticket, so lookups never queue behind each other. | the ticket is let go: the object then deletes all it holds |
| Each source's tries at starting and at recovery | One `Index` object per source and kind, `rate:start:<source>` | Exact, and one per source, so no single counter. | its window ends: an alarm deletes all it holds |

A household's object asks these before its transaction and passes the answers in (`DoTx::household_count`,
`DoTx::owners`). Setting a recovery code claims the ticket in its index first, so two households can never hold
one; if the rules then refuse, a claim this request made is let go, and after the commit the old ticket is let
go. A lookup that finds a stale ticket is still refused by the rules, which check the ticket against the
household's own record. Asking which household a ticket is for only reads: a lookup of a ticket nobody holds
leaves nothing behind.

The source is the caller's address as Cloudflare saw it (`CF-Connecting-IP`). An IPv6 address counts by its
/48: that's the most an ordinary customer is given for one site (RFC 6177 recommends a /48 or a /56), so they
can't multiply their allowance by picking addresses inside it, as they could with a /64. A determined source
with many /48s (a hosting provider's customer, say) is what Cloudflare's own rate limit in front is for, a
required step in DEPLOY.md.

### What a request may store, and when

A request stores nothing until it has passed the rules' own checks:

| Request | First thing it may store |
|---|---|
| Start | The household's tables and record, made in the transaction of a start that succeeds, after the rules' verdict (signature, shape) and a place in the registry. A start that doesn't check out reserves and stores nothing. |
| Join, use recovery | Nothing, unless the household exists; then the rules' own checks come before any write. |
| Any signed request | The device's nonce, once the signature checks out, as on the plain server. For a household that doesn't exist, nothing: the object answers from the rules over an empty storage in memory. |
| A recovery lookup | Nothing for the ticket; the source's rate window, until it ends. |

`check.sh` shows it on the deploy build: after 120 requests that don't check out (strangers' signatures,
signatures of zeros, joins and starts that fail their own checks, lookups of tickets nobody holds), no object
holds a table or row of the mailbox's except the source's rate windows, and once those windows pass, none
does. (The local runtime makes an empty database for every object asked anything, even one that touches no
storage; the check reads each one and counts what the mailbox wrote.)

### Files

A file's bytes go to R2 only once the rules would accept it: the object asks the rules for their verdict in a
transaction it then rolls back, records the name it will upload under (`<household>/<address>/<n>`, never used
before) as pending with the time, uploads the bytes, and then runs the rules for real. That transaction records
the file (with its size and SHA-256), adds its size to the household's `used_bytes`, which is what the storage
limit counts, and clears the pending record, so a file counts once and only if it's kept. If it's refused after
all, the object is deleted. If the object is reset between the upload and the record (every deploy resets
objects), the pending record stays, and an alarm an hour later deletes the bytes. Fetching reads the bytes from
R2, checks their size and SHA-256 against the record, and hands them to the rules; a resend of a file already
stored is answered from the record, without reading anything back.

### The queue

The mailbox is a queue (formats sections 14 to 18; the rules are in `crates/mailbox/src/rules/queue.rs` and
`copies.rs`). What a household's object holds, and for how long:

| Held | Where | How long |
|---|---|---|
| Bundles | `item` | Until every device that belongs has said it stored them, plus the grace period (`grace_ms`, 3 days); never past the limit (`limit_ms`, 30 days from arrival). A device that has never said how far it has stored holds back everything after its start, the limit included. `"limit_ms": null` keeps everything |
| Membership changes, the member list, sealed keys | `item`, `household`, `sealed_key` | Always |
| Files' bytes | R2, recorded in `file` with who holds them | On the same rule as bundles; a dropped file's row goes at once and its bytes at the next sweep |
| Copies left with an invite or for a request | `copy`, `copy_part` (base64, a part per row) | Until the device it's for says how far it has stored, the invite is used without it or cancelled, or its time is up (an invite's day; a request's `want_ttl_ms`, a day) |
| Positions, copy requests, files wanted | `queue` (one row) | While the device belongs; requests and notes for their time |
| Wake addresses | `wake` | While the device belongs |

A bounded step of tidying (`tidy_batch` bundles and files, 64) runs inside the transaction of each signed
request, at most every `tidy_every_ms` (10 minutes) unless the last step had more to do, and in the object's
alarm. After any request the object makes sure an alarm is set within the hour; the alarm takes up to 16 steps,
sweeps R2, and sets itself for the soonest moment something left may go (never sooner than a minute away), or
not at all if nothing it holds ever goes. Every step is one transaction: stopped anywhere, the household is as
it was before the step or after it. Bytes dropped come off `used_bytes` in the same step, so the household's
limit counts what it holds.

**Waking.** When a rule stores something for the household (a bundle, a membership change, a copy request or
its answer, a wanted file), it notes the other devices' wake addresses. Once the transaction is kept, the object
sends each a `POST` with no body in `waitUntil`, ignoring the answer: the request has been answered already. An
address is kept only if `homefellow_wake_client::check_wake_address` accepts it against `wake_relays`, and is
checked again before it's rung, so taking a relay off the list stops its rings at once. The test build records
rings in a table instead, so no test reaches the network.

**Tables from before.** A household's tables are brought up to date on its first request or alarm after a
deploy (`store::migrate`, steps counted in a `meta` row, each step one transaction). `check.sh` runs this on a
household stored by main's build.

### Memory

Cloudflare gives an isolate 128 MB, shared by every request it serves at once (and possibly by several
objects). So a body is read only once its estimated cost fits within a budget of 80 MB per isolate
(`src/budget.rs`), alongside everything else being read there; a request that can't get room waits up to 10 s
and is then told to try again (`too_many_tries`, with when).

| Where | Held at most, for a body of B bytes | Peak |
|---|---|---|
| The front Worker, while it reads | the body (B), then the copy it passes on (B): 2 B | about 28 MB for a 10 MB file (the deploy configuration), 45 MB for a 16 MB one (the rules' default) |
| The household's object | the copy passed to it (B), the body as read (B), the file decoded from it (3/4 B), the copy R2 takes (3/4 B): 3.5 B | about 49 MB for a 10 MB file, 79 MB for a 16 MB one |
| Any other request | at most 2 B or 3.5 B of a small body (under 400 KB) | under 1.5 MB |

Several at once can't reach the isolate's limit because each request holds its share of the budget for as long
as it holds its body, and the shares in one isolate never add up to more than 80 MB, leaving 48 MB for the
runtime, the program (1.2 MB of WebAssembly) and their bookkeeping. The front Worker gives its share back once
it has passed the body on, since from then the object counts the copy. Only the file path may carry a large
body (`wire::body_limit`: a file's limit in base64 plus 64 KB; a part of a copy, 1 MB in base64 plus 64 KB, about
1.4 MB; every other path the largest bundle, welcome package or wake address plus 64 KB, about 400 KB). The front Worker reads only the household from a file's
request, skipping the file without decoding it, and a request whose `Content-Length` is over its path's limit is
refused before anything is read.

What can't be done is checking a file's signature before its bytes are read: a request's signature covers the
hash of its whole body, and the household it names comes last in the body's canonical order. Checking the small
signed part first would need the protocol to sign a file's hash separately (see [deployment limits](DEPLOY.md)). The figures
above are estimates from what each step holds; the isolate's real use can only be seen on Cloudflare (its
dashboard shows memory per Worker), which is one of the staging checks in DEPLOY.md.

## What was found about the platform

Looked up in Cloudflare's documentation on 2026-11-23. Prices in US dollars.

### Rust on Workers

- Rust runs as WebAssembly through [workers-rs](https://developers.cloudflare.com/workers/languages/rust/) (the
  `worker` crate), built by `worker-build`, which runs `wasm-bindgen` and `wasm-opt` and makes the JavaScript
  entry. Durable Objects are written in Rust too, with SQLite storage (`state.storage().sql()`).
- The rules, with ed25519-dalek, x25519-dalek (through crypto_box), chacha20poly1305, sha2, hkdf and serde_json,
  compile for `wasm32-unknown-unknown` unchanged. The Worker is 1.23 MB (375 KB compressed); the limit is 64 MB.
- `worker` 0.9 binds `cloudflare:workers`' tracing API, which the local runtime that came with wrangler 4.120
  (workerd 1.20260801) doesn't have: every request failed. The Worker pins `worker` 0.8.7 and `worker-build`
  0.8.7, which work locally and on Cloudflare. Moving to 0.9 needs a newer wrangler.
- The `worker` crate's `Storage` has no `transactionSync`; the Worker calls it on the raw storage object.
- A panic aborts the WebAssembly instance (`panic=abort`); the rules aren't meant to panic on any input.
  `worker-build --panic-unwind` (nightly Rust) would turn a panic into a failed request.

### Durable Objects with SQLite

From [the SQLite storage API](https://developers.cloudflare.com/durable-objects/api/sqlite-storage-api/) and
[limits](https://developers.cloudflare.com/durable-objects/platform/limits/):

| | |
|---|---|
| SQL | `sql.exec` is synchronous; `BEGIN` and `SAVEPOINT` are refused, `transactionSync` is the way |
| Per object | 10 GB stored, 128 MB memory, about 1,000 requests a second |
| A string, blob or row | 8 MB at most |
| A statement | 100 KB, at most 100 bound values |
| CPU per request | 30 s by default, up to 5 minutes |

One object per household fits. Its largest rows: a bundle's record (a bundle is at most 256 KB, about 350 KB as
JSON), a device's nonces (at most 4,096, about 200 KB), and the household record, which grows with the member
list (at most 1,024 devices ever). The household limit (2 GB by default) is well inside 10 GB, more so since
files are in R2. A collect reads rows one at a time and stops at its page's size, so a page never holds more
than about 4 MB.

### Limits and prices that matter

From [Workers pricing](https://developers.cloudflare.com/workers/platform/pricing/),
[Workers limits](https://developers.cloudflare.com/workers/platform/limits/),
[Durable Objects pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/) and
[R2 pricing](https://developers.cloudflare.com/r2/pricing/):

| | Free plan | Paid plan ($5 a month at least) |
|---|---|---|
| Worker requests | 100,000 a day | 10 million a month, then $0.30 a million |
| Worker CPU | 10 ms a request | 30 million ms a month, then $0.02 a million ms; 30 s a request by default |
| Durable Object requests | 100,000 a day | 1 million a month, then $0.15 a million |
| Durable Object duration (128 MB per object while it runs) | 13,000 GB-s a day | 400,000 GB-s a month, then $12.50 a million GB-s |
| SQLite rows read | 5 million a day | 25 billion a month, then $0.001 a million |
| SQLite rows written | 100,000 a day | 50 million a month, then $1.00 a million |
| SQLite stored | 5 GB | 5 GB-month, then $0.20 a GB-month |
| R2 stored | 10 GB-month free | then $0.015 a GB-month |
| R2 writes (Class A) | 1 million a month free | then $4.50 a million |
| R2 reads (Class B) | 10 million a month free | then $0.36 a million |
| R2 egress | free | free |
| A request's body | 100 MB (Free and Pro zones) | 100 MB, 200 MB on Business |

SQLite storage billing was announced for January 2026; these figures assume it is on. An object is billed for
duration only while it runs: one with nothing pending can hibernate and isn't billed. The mailbox's objects keep
no connections open.

A signature check (Ed25519) takes tens of microseconds natively and a few times that in WebAssembly, so well
under a millisecond of CPU; this wasn't measured on Cloudflare. The most CPU a request takes is a large file:
its JSON (base64) is skimmed by the front Worker for the household and read in full by the household's object.
That needs the Paid plan (10 ms isn't enough), and `wrangler.toml` allows 5 s.

### A rough monthly cost

`docs/sync.md` gives a total for 40,000 households, not the traffic behind it, so these are the assumptions:

| Per household, a month | |
|---|---|
| Devices | 3 |
| Requests | 4,000: each device opens or is woken about 40 times a day and collects, plus about 300 bundles sent |
| SQLite rows written per request | about 2.4: every signed request keeps its nonce (1); a bundle adds its row and the household record; the queue's record is written when a device says how far it has stored and at each step of tidying (at most every 10 minutes); a bundle dropped is a row deleted |
| Sealed changes arriving | about 1 MB a month, kept at most 30 days |
| Photos | 10 of 1 MB each a month, each fetched by the other 2 devices, kept until all three hold them plus 3 days |
| Alarms | about 1,000 a month (one within the hour after a burst of requests, then one when the next thing may go) |
| Wall time per request in the household's object | about 10 ms |

A queue holds about a month of changes at most, so what's stored stops growing after the first month:

| | 1 household | 1,000 households | 40,000 households |
|---|---|---|---|
| Requests a month (and alarms) | 4,000 (1,000) | 4 million (1 million) | 160 million (40 million) |
| Worker requests and CPU | included | included | $45 + $2.60 |
| Durable Object requests, alarms included | included | $0.60 | $30 |
| Durable Object duration | included | included (6,000 GB-s) | included (250,000 GB-s) |
| SQLite rows written | included | included (10 million) | $335 (384 million) |
| SQLite stored (a month of changes, nonces, member lists) | included | included (1.5 GB) | $11 (60 GB) |
| R2 stored and requests (photos for 3 days, or 30 at most) | included | included | $6 (about 400 GB at most) |
| Wake rings (a `fetch` from the object) | included | included | included: subrequests aren't billed |
| **A month** | **$5** (the minimum; the Free plan would do, except for large files) | **about $6** | **about $430, and not growing** |

Kept for good, the same households cost about as much in their first year and then more each month (storage
grew by about 12 MB a household a year). The largest line is now rows written: mostly the nonce every signed
request keeps against replays, then the queue's own record. The relay that turns a ring into a push is its own
service, with its own costs.

## What the platform takes over, and what can't be tested locally

| On the plain server | On Cloudflare |
|---|---|
| Its own HTTP reader: a 16 KB head, a deadline per request, read and write timeouts, at most 64 connections (`Config::http_*`) | Cloudflare's front end reads HTTP and holds connections; the `http_*` limits aren't used. A body over 100 MB is refused with 413 before the Worker runs. |
| The rate limits track at most 10,000 sources at once (`recovery_sources`) | Each source is its own object, deleted when its window ends, so nothing needs that bound. |
| A body's size is refused by its path's limit and its `Content-Length` before it's read | The same, and a body with no length said is read only up to the limit, within the memory budget. |
| A request whose answer was lost, retried | The same rules, the same answers (tested). |

`wrangler dev` itself (4.120) exits when a client closes the connection in the middle of a request's body, even
in front of a Worker of three lines of JavaScript, and mishandles a body the Worker refuses without reading. So
the review's probes that promise a huge body and send none can't be run locally; the tests send every body they
promise, and the oversized ones wait for the Worker to close. For the same reason the test build reads a refused
body to its end, throwing it away, before answering; a deployed build never reads past the limit (`drain` in
`src/lib.rs`), and the deploy build's checks don't send an oversized body.

The local development proxy also loses its runtime now and then under load (`Error inside ProxyWorker:
Network connection lost` in wrangler's debug log, after which wrangler exits; every request of ours had
answered). That proxy isn't part of a deployment. `check.sh` runs four tests at a time, which makes it rare, and
reruns once from fresh state only when wrangler's own log shows that error; any other exit is a failure.

Two things can only be seen on a real account: the isolate's memory under the budget above, and the source as
Cloudflare's `CF-Connecting-IP` header gives it (locally it's whatever `wrangler dev` sets). DEPLOY.md makes the
first deployment a staging one, with named checks for both.

Over HTTPS `wrangler dev` serves only a certificate it's given (`check.sh` makes one); its own certificate is
marked as an authority, which rustls rightly refuses for a server.

## The checks

```sh
services/mailbox/check.sh
```

It needs Wrangler 4.158.0 on PATH (see [local setup](DEPLOY.md)), `worker-build` 0.8.7 (`cargo install worker-build --version 0.8.7 --locked`),
Rust's `wasm32-unknown-unknown` target, `openssl` and `curl`. It takes about a minute and a half once built. No
account, no login, no network beyond 127.0.0.1 (`worker-build` fetches `wasm-opt` and `esbuild` the first time).

1. Runs the Worker's own unit tests natively (the memory budget, sources).
2. Builds the Worker as it would be deployed and fails if anything a test can set is in it (see below).
3. Builds it with the test hooks and starts two `wrangler dev`s from fresh, empty state: one over HTTP, one over
   HTTPS with a certificate authority and certificate it makes. Runs every test marked as needing wrangler:

| Tests | What they show on the Worker |
|---|---|
| `crates/mailbox/tests/conformance.rs`, module `wrangler` | Every request and every refusal of the conformance suite, through `homefellow-mailbox-client`, the fourth way beside memory, SQLite and the plain server (25 tests) |
| `crates/mailbox/tests/queue.rs`, module `wrangler` | The queue the same four ways: positions, nothing dropped before every device has said, the grace period, the limit (a device never back; back at day 29 and at day 31), keep-everything, pruning a step at a time, a full household freed, invites' copies and who may fetch them, copies on request and two answers racing, expiry, removed devices, the header checks and limits, files held and wanted (21 tests) |
| `crates/mailbox/tests/review.rs`, module `wrangler` | The first review's cases: a replay after the clock steps back, a device corrected after running ahead, the narrowed window and the nonce bound, a lost send answer, a different bundle under the same numbers, a lost join answer, the caps on households, devices and waiting invites, recovery in a full household, recovery's rate limits (12 tests, also run over memory, SQLite and HTTP) |
| `crates/mailbox/tests/wrangler.rs` | Hostile HTTP gets the same typed refusals as from the plain server; a body over its path's limit is refused, said up front or sent in chunks; connections stopped part-way hold nothing up; a write failing at each point inside a removal leaves nothing half-made; a 15 MB file in and out of R2; HTTPS with the client's TLS; rings made once per stored item to every other device, after the request; the alarm tidying a household nobody asks of and its dropped file leaving R2. The second review's probes: a file refused after its upload leaves no bytes (a), recovery tickets let go and never shared (b), refused starts take no place (c), a client gone after sending an 8 MB file (d); and orphaned upload bytes swept |
| `crates/mailbox-client/tests/wrangler_devices.rs` | Two of the core's devices: start, invite, join, save, sync, a third device removed, and every device lost and the household recovered from the words |

4. Starts the test build again on a copy of `fixtures/main-before-queue` (a household main's build stored: two
   devices, four bundles, a photo, an old-shape wake address, an invite waiting) and runs
   `crates/mailbox/tests/migration.rs`: the tables are migrated, everything is there in order, the count carries
   on, nothing goes while the old app never says how far it has stored, and once it does the queue's rules apply.
5. Starts the deploy build under `wrangler dev` with `wrangler.toml` itself, its placeholders filled locally (no
   account line, no route, a local name) and its start and recovery windows shortened to 4 s, and runs
   `crates/mailbox/tests/deploy_build.rs`, which sends no test hooks it relies on: requests that don't check out
   leave nothing stored (the review's probe of 40 unsigned reads and 30 lookups, and more), rate windows are
   deleted when they end; start, invite, join, send, collect and a 2 MB file work on the real clock; a stale
   request, an unknown household and a stranger are refused; every test header and a client-sent `hf-context`
   are ignored (the same run again with all of them sent); and starts are limited by the caller's address,
   whatever source a header claims (the review's probe e).
6. Stops every `wrangler dev` by its process id (each runs in a session of its own, so this stops the runtime it
   started too) however the script ends, and removes their state; logs of a failed run are kept in
   `cloudflare/target/check-logs`.

`scripts/test.sh` doesn't run these: they're marked `#[ignore]` and need `wrangler dev`.

### The test hooks

The tests set the mailbox's clock, its limits and the source they count as, fail a write, stop after an upload
or sweep at once, or run what the alarm does, with headers a test build reads (`homefellow-test-now`, `-config`,
`-source`, `-fail-write`, `-abandon-upload`, `-sweep-age`, `-alarm`). They can't exist in a deployed build:

- The code that reads them, the header the front Worker passes them to an object in (`hf-context`), the
  context's fields that carry a namespace or a failure, and the failures themselves are compiled only with the
  `test-hooks` Cargo feature (`src/context.rs`, module `test_hooks`). In a deployed build each object reads its
  own clock (`Date.now()`) and its own configuration (`MAILBOX_CONFIG`), the front Worker passes neither, and
  nothing fails on purpose.
- Only `wrangler.local.toml` (used by `check.sh`) runs a build with the feature, and a deploy with that file
  fails. `wrangler.toml` builds without it.
- `check.sh` searches the deploy build for every one of those names and messages, checks they do appear in the
  test build (so the search can't pass by accident), and then runs the deploy build with every test header and a
  forged `hf-context` sent, and sees them ignored.
