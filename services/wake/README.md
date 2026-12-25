# The wake relay

Only an app's publisher can send a push to its app, so a family's own mailbox can't wake the Homefellow app on an
iPhone. The wake relay does that one thing, for any mailbox (ours or a family's own), and learns as little as it
can. It's optional: without it everything works, and devices catch up when they're opened or when the system lets
them run.

It's a Cloudflare Worker in Rust with three kinds of Durable Object, built like the mailbox's Worker
(`cloudflare/`). The shapes a device and a mailbox use are in `crates/wake-client`.

**Anonymous service counters:** When the optional `METRICS` Workers Analytics Engine binding is configured
(`src/metrics.rs`), the relay emits aggregate registration/renewal totals (carrying platform, environment, and the
aggregate active tally), ring delivery outcomes (`delivered`, `held`, `retried`, `dead`, `dropped`, `unknown`), and
typed HTTP refusal counts (`bad_request`, `topic_not_served`, `platform_not_served`, `too_many_tries`, `full`,
`unavailable`). These metrics exclude wake URLs, wake IDs, push tokens and IP addresses.

## How it's used

1. **The app registers** its push address and gets back a **wake address**, an unguessable URL:

   ```http
   POST /v1/register
   {"push": {"platform": "apns", "token": "<64 hex>", "environment": "production", "topic": "org.homefellow.app"}}

   200 {"wake": "https://<wake-hostname>/w/<66 hex>"}
   ```

   `environment` is `sandbox` for a build run from Xcode. To renew, the app sends its current wake address too
   (`"current": "https://…/w/…"`) and gets the same one back. Without it, or with one that's no longer its
   own, the old address stops and a new one is returned. Knowing a token is never enough to learn its wake
   address.

2. **The app gives the wake address to its mailbox** (the mailbox's "Set how to wake me", `SetWake.address`).
   The mailbox keeps it only if `homefellow_wake_client::check_wake_address(address, relays)` passes: `https`,
   on one of the relays the mailbox's operator listed (ours lists ours; a family's own mailbox lists whichever
   it trusts), never a loopback, private, link-local or local host, under `/w/`. So nobody can point a mailbox
   at anything else.

3. **When the mailbox stores something for the household,** it rings each other device's address: `POST` with
   no body, no headers that matter and no authentication. The URL is the capability. With
   `homefellow_wake_client::ring(address, relays)`, the address is checked again, the call gives up after
   2 seconds, reads at most 1 KiB of an answer, and never fails its caller.

4. **The relay sends that device one empty background push:** `{"aps":{"content-available":1}}`, with
   `apns-push-type: background`, `apns-priority: 5`, `apns-collapse-id: wake` (pushes still waiting for a
   phone that's offline replace each other) and an expiry of a day. Nothing else.

5. **A device leaves** with `POST /v1/unregister {"wake": "<its wake address>", "push": <its push address>}`.
   Both are needed, so neither a mailbox (which knows only the first) nor anyone holding a token (only the
   second) can remove it. The answer is 204 whether or not anything was removed.

| Request | Answers |
|---|---|
| `POST /w/<anything>` | 204, always the same, after the same work whatever the address. The push, if any, follows. |
| `POST /v1/register` | 200 with the wake address, or a refusal (below) |
| `POST /v1/unregister` | 204 once it reads, 400 if it doesn't, 429 if the source is over its limit |
| Anything else | 404 or 405 |

A refusal is JSON tagged by `error`, each its own value (`homefellow_wake_client::Refusal`):

| `error` | Status | Means |
|---|---|---|
| `bad_request` (with `problem`: `not_json`, `too_large`, `token`, `topic`) | 400 | The request's shape |
| `topic_not_served` | 403 | Not an app this relay pushes to, or a sandbox token where sandbox is off |
| `platform_not_served` | 501 | FCM, for now (below) |
| `too_many_tries` (with `retry_after_secs`, and `Retry-After`) | 429 | Too many registrations from this network lately |
| `full` | 503 | No room: the relay, or this push address's shard, holds as many as it's set to. Only a renewal gets through |
| `unavailable` | 503 | It can't serve now |

## What it stores

Per registration, in its shard's SQLite database:

| Kept | As |
|---|---|
| The wake id | Its SHA-256 only: a copy of the database can't ring anyone |
| The push address | Platform, environment, topic (the app's bundle id) and token; and the SHA-256 of platform and token, so one push address has one registration |
| When it was made, last renewed, last rung | To the day only |
| When a held ring or a refused push will be tried, and how often it was refused | Only while one is waiting |

Besides: each shard keeps the limits it was last given; the tally keeps each shard's count; each registering
source's limit is kept in an object named by its address (an IPv4 address, or an IPv6 /64, and its /48) until
the limit has refilled (at most 30 minutes with the deploy configuration), then deleted.

Nothing about households, mailboxes or people: the relay is never told which household, which mailbox or what
changed. Each address's ring rate limit and the pause on sending (below) are held in memory only.

## Logs

**Nothing on a ring's path writes to the log.** Cloudflare's invocation logs and traces, which would record
each request's URL, are turned off explicitly in every wrangler file, and DEPLOY.md's staging check searches the
deployed logs for `/w/` before any phone is pointed at it. What is logged, each line of a fixed kind with no
address in it:

| Line | When |
|---|---|
| `register: new`, `register: renewed`, `register: refused, full`, `register: not served here`, `register: too many from one source`, `unregister: done` | Each registration or removal |
| `alert: registrations are near full (80% of max_registrations)` | Once, when the tally crosses it |
| `alert: a shard is near full (80% of shard_cap)`, `alert: a shard is full (shard_cap)` | When one shard crosses it, and each refusal for it |
| `alert: sending paused for 600 s: apple answered 403 InvalidProviderToken` | At most once per pause per copy of the relay: the publisher's key is the problem |
| `shard summary: delivered …, held …, retried …, removed …, dropped …` | Once a day per shard, from its alarm, if it did anything |

check.sh fails if the Worker writes a line of any other kind, any long run of hex, or any part of an address;
and if `wrangler dev`'s own local observability store, or any file of the relay's state, holds a wake address.

## What it can and can't learn

**Can't:** which household or mailbox a device belongs to (beyond what traffic shows, below), anything in a
household, who anyone is, or what changed. A ring carries nothing but the address.

**Can,** and the honest limits of the above:

- A device's push token, and which app and environment it's for. The token is what Apple uses to reach that app on
  that device; on its own it names no one.
- The network address a device registers from and a mailbox rings from. The relay uses the first only for its
  limit and never stores the second, but Cloudflare sees both, and whoever runs the account can see request
  analytics, which may include sampled paths (wake addresses) in the dashboard.
- From traffic, not from storage: a mailbox rings all of a household's other devices at about the same moment
  from the same address, so someone watching the relay's traffic as it happens could guess which devices share
  a household. Nothing that would let the relay do so later is kept.

**A mailbox learns nothing from the relay's answer.** Every ring is answered 204 with the same headers and no
body. For any id of the right shape the front makes one call to its shard, and the shard does one read and
answers the same way. Everything that differs (the push, holding a ring for later, noting the day) starts after
that answer. check.sh compares the work done before answering for live, held, dead, removed, rotated and made-up
addresses and fails if it differs. Measured locally against a stand-in Apple that takes 300 ms to answer (150
pairs, a real address against a made-up one in the same shard, alternating):

| Build | Within the burst (every ring pushes) | Past the burst (held) |
|---|---|---|
| Deploy build | real 1.35 ms (p90 1.93), made-up 1.35 ms (p90 2.01) | real 1.17 ms (p90 1.81), made-up 1.16 ms (p90 1.68) |
| Test build | real 1.32 ms (p90 1.75), made-up 1.34 ms (p90 1.97) | real 1.28 ms (p90 1.84), made-up 1.26 ms (p90 2.04) |

Production timing can't be measured here.

## Rings, limits, retries

- **Per wake address:** a burst of 3 rings, then one per 20 seconds (a generic cell rate algorithm in one
  number). A ring over the limit is answered like any other. The first one held back is pushed by the shard's
  alarm as soon as the limit allows, and any more before then fold into it. Apple's `apns-collapse-id` folds
  pushes waiting for an offline phone the same way.
- **When Apple refuses for a while** (403, 429, 5xx, or no answer), the push is held and tried again: after
  30 seconds, doubling up to an hour between tries, for 30 tries (about a day). A ring that comes meanwhile is
  folded in. A refusal that would only come again (a 400 other than a dead token, a 413) isn't retried.
- **When Apple refuses the provider token (any 403), or answers 429 ten times in a minute,** all sending pauses
  for 10 minutes (`pause_ms`, `pause_after_429s`), so the publisher's key isn't throttled further. Pushes due
  in the pause are held to its end. Each copy of the relay keeps its own pause and learns from its own next
  push, so at most one push per copy reaches Apple in a pause it hasn't heard of.
- **So:** the last ring for a device is never simply dropped. It is pushed when the rate limit allows, or tried
  again for about a day while Apple refuses, and Apple keeps it for a day while the phone is offline. After
  that, the device catches up when it's next opened.
- **iOS has its own budget** for background pushes and may hold or drop them (Apple's guidance is a few an hour).
  The relay's limit is above that, so the phone decides, not the relay.
- **The rate limit is in memory, not storage.** A ring then writes nothing. A shard leaves memory only after more
  than a minute with no request at all, longer than any address takes to refill its burst, so this changes
  nothing a mailbox could see. A redeploy resets it, which lets one more burst through.
- **Dead registrations go:** APNs 410, or 400 `BadDeviceToken` or `DeviceTokenNotForTopic`, removes the
  registration.
- **Idle registrations go:** one neither renewed nor rung for 30 days is removed by the shard's daily alarm. The
  app renews when it opens (at most once a day is plenty).

## Registration limits

Registering must not be free for anyone on the internet. With no account and no device check yet, the lightest
honest measures are:

| Measure | Deploy setting | Why |
|---|---|---|
| Per IPv4 address or IPv6 /64 | 30 at once, then 1 a minute | Phones behind a carrier's shared IPv4 address (CGNAT) must still get through, so it's generous. A carrier gives each phone its own /64 |
| Per IPv6 /48 | 300 at once, then 10 a minute | One /48 (free from a tunnel broker) holds 65,536 /64s; without this it would be 65,536 × 30 at once |
| In total | 10,000 (staging 2,560), counted by the tally | A circuit breaker: a flood fills the relay, not the bill. Alert at 80% |
| Per shard | 2,000, whatever the total | Bounds one object. A shard's fair share at 100,000 devices is about 390, so 2,000 is five times that. Tokens aren't checked with Apple, so anyone can make tokens that all fall in one shard (one in 256 random tokens does). With a cap of 40 (the share of 10,000), 40 such registrations from two IPv4 addresses would block 1/256 of devices. With 2,000, filling one shard takes 67 IPv4 addresses, or a /48 for about three hours, and the alert fires at 1,600 |
| Only our apps | `topics` lists the bundle ids pushed to | The relay won't push for other apps, and Apple would refuse anyway |

**When full, only a renewal gets through:** a registration that shows its current wake address. Everything
else, a new token or a registered one without its address, gets the same `full`. So a full relay, or a shard
filled on purpose, never shows whether a token is registered. The relay's cap and a shard's give the same
answer.

**Later: App Attest.** Apple's App Attest lets the relay check that a registration comes from a genuine copy of
the app on a real device. That's the right answer, and the place for it is ready: `RegisterRequest` grows an
optional attestation (first registration) or assertion (renewal) field, the Worker checks it in `register`
before the source limits, and the limits relax. It needs the App Attest entitlement and a small store of
attested key ids; not built.

### The abuse cases considered

| Case | What stops it |
|---|---|
| Ringing someone else's phone | It needs their wake address, which only their mailbox and their device hold: 32 random bytes. A wrong guess gets the same 204, after the same work, as a right one. |
| Learning whether an address one once held is still live | The same answer after the same work (above). |
| Ringing a phone too often | The per-address limit; then iOS's own budget. The push carries nothing. |
| Flooding registrations | The per-/64 and per-/48 limits, the total cap and the shard cap (with alerts); fake tokens are removed on their first ring (Apple says `BadDeviceToken`) or after 30 idle days. A determined attacker with many addresses can still fill the cap and make new registrations wait. Waking is optional and nothing else breaks. App Attest closes it. |
| Filling one shard to block a 256th of devices | The shard cap is 2,000, not its share (above). Filling one is an alert, not a silent failure. |
| Keeping a device unwoken | **Someone holding a device's push token can keep that device unwoken for as long as they keep re-registering it.** Each registration with the token makes a new address and stops the old one. The device repairs it at its next renewal (when opened), which finds its address no longer current and gets a new one for its mailbox. Re-registering once a minute (the per-source refill) would undo each repair. The token is hard to get: only the device, Apple and the relay hold it. Until App Attest, which closes this, that's accepted. Registering never reveals the device's address, and removing needs both the address and the token. |
| Probing whether a token is valid or registered | Registering never contacts Apple. Its answer is the same for any well-shaped token, and when full the same whether or not it's registered. Ringing is answered before the push. |
| Ringing random addresses to run up the bill | Each costs a Worker request and, for well-shaped ids, a Durable Object request. Cloudflare's own DDoS protection applies, and a rate-limiting rule can be added in front (DEPLOY.md). |
| Pointing a mailbox at an internal address | `check_wake_address` and `ring` accept only https on listed relays, never a private host. |
| Reading the database | Wake ids are stored only as hashes. Tokens are there (they must be, to push), but tokens alone can't reach a device without the team's push key. |
| Reading the logs | No ring is logged; request URLs aren't logged. |

## Storage: Durable Objects with SQLite, not KV

At 100,000 devices, each rung a few times an hour (say 3), that's about 216 million rings a month.

- **Workers KV** would need a read per ring and, for any rate limit, a write: about $108 a month of reads and
  over $1,000 of writes at KV's prices, with only one write a second per key, and eventual consistency (a
  change can take a minute to be seen elsewhere), so neither the limit nor "replace this registration" could
  be exact.
- **Durable Objects with SQLite** cost a request per ring ($0.15 a million), a row read (25 billion a month
  included) and, with the limit held in memory, no write. Each operation on a registration is one transaction
  in one place. 256 shards keep each small (about 400 registrations each at 100,000) and far below an object's
  throughput (about 1,000 requests a second each; the whole relay averages under 100). The tally is touched
  only by registrations, not rings.

The shard is the first byte of the hash of the push address, written into the wake id itself, so a ring finds
its shard with no lookup.

## A rough monthly cost

On the Workers Paid plan, at the prices published when this was written (check them: they change), for 100,000
devices each rung 3 times an hour (about 216 million rings a month) and renewing once a day (3 million
registrations a month):

| Part | Use | Cost |
|---|---|---|
| Workers Paid plan | | $5 |
| Worker requests | 219 M, 10 M included, $0.30 a million | about $63 |
| Worker CPU | about 1.5 ms a request (an estimate, not measured on the platform): 330 M ms, 30 M included, $0.02 a million | about $6 |
| Durable Object requests | 216 M rings, about 22 M alarms for rings held back (say 10%), about 15 M for registrations (limits, tally, shard): 252 M, 1 M included, $0.15 a million | about $38 |
| Durable Object duration | The shard now sends the push itself, so it's active while Apple answers: about 0.15 to 0.2 s × 216 M × 128 MB = 4 to 5.4 M GB-s, 0.4 M included, $12.50 a million | about $45 to $63 |
| Rows written | one a day per registration that's rung (3 M); about three for each ring held back (65 M); about six per registration (limits, alarms, renewal: 18 M). 86 M, 50 M included, $1 a million | about $36 |
| Rows read and storage | about 1 row a ring (25 billion included); about 30 MB stored (5 GB included) | $0 |
| Workers Logs | No line per ring. About 3 M a month (registrations), a few thousand shard summaries and alerts. 20 M included, then $0.60 a million | $0 |
| **Total** | | **about $195 to $215 a month** |

The rise from the first estimate ($125) is the push moving into the shard. The shard's duration, about $50,
pays for a reply that takes the same time whatever the address. Logging a line per ring, as at first, would have
added about $250 (430 M events). At one ring per device an hour, about $55. Most of it is per request or per
push, so it scales with rings, not devices. The mailbox's own request to the relay is the mailbox's cost.

## Platforms

- **APNs** is built. The provider token is a JWT signed ES256 with the team's push key. Its time is the start of
  the current 40-minute period and its signature is deterministic (RFC 6979, the `p256` crate rather than
  WebCrypto, whose signatures are random), so every copy of the Worker everywhere makes the very same token in a
  period. Apple refuses a sender who changes its token more often than every 20 minutes; with one token per
  period from every copy, that can't happen, and no copy needs to ask another. Near a period's boundary, copies
  whose clocks differ by a moment briefly send the old and new tokens in turn. Whether Apple counts that is
  unknown: watch staging for `TooManyProviderTokenUpdates` (it pauses sending, and says so). The host is set per
  environment (`APNS_PRODUCTION_URL`, `APNS_SANDBOX_URL`), which is how the tests point it at a stand-in.
- **FCM** (Android) is a marked stub (`src/push.rs`, `mod fcm`): the shapes, storage, rings, limits and removal
  are shared and tested with APNs; registering an FCM token is refused with `platform_not_served` until the
  sender (and its service-account secret) is built. The stub says what that takes.

## What only a deployment can show

- **HTTP/2 to Apple.** APNs speaks only HTTP/2. Locally `wrangler dev` talks HTTP/1.1 to the stand-in;
  deployed, the platform's `fetch` negotiates HTTP/2 with Apple (others send APNs from Workers this way). The
  staging check in DEPLOY.md is the first real test of it.
- Apple accepting the provider token, and its real answers.
- Whether the deployed Workers Logs keep anything that holds a URL (DEPLOY.md's staging check searches for
  `/w/`).
- `CF-Connecting-IP` (locally there's none, so every request counts as one source unless a test sets one).
- Reply times in production, and how long a shard stays in memory.

## The checks

Use [Wrangler 4.158.0 on PATH](DEPLOY.md) for both local Worker suites.

```sh
services/wake/check.sh        # all of it, on this machine: about two minutes after the first build
```

1. The Worker's unit tests and clippy, natively. They cover the token and its renewal at a period's boundary,
   the push's headers, Apple's answers, the retry backoff and the pause, the rate limit, ids and shards, sources
   by /64 and /48, the configuration's bounds and alerts, and storage's columns for both platforms.
2. Builds the deploy build and checks no test hook is in it (`wake-test-`, `/test/` don't appear); then the
   test build.
3. Makes a P-256 key for the run (as Apple's `.p8` is), starts `wrangler dev` with the test build and the local
   observability store off, and points Apple's two hosts at a scripted stand-in the tests run on 127.0.0.1
   (`tests/common`). The stand-in checks each push's path, headers, body and provider token (ES256 against the
   run's public key, its key id, team and time) and answers as a test asks. `tests/relay.rs` covers:
   - register, ring and the push;
   - the rate limit, and the one push for all those held back;
   - dead tokens removed, with the mailbox seeing 204;
   - retries with backoff, and their end;
   - the pause on a refused token, and on many 429s;
   - a bad address indistinguishable from a good one, and the same work before answering for every kind of
     address;
   - renewal and rotation, and removal;
   - the limits per source, per /64 and per /48, the total cap with only renewals through, and the shard cap
     with its alerts;
   - the 30-day idle sweep freeing its place;
   - the source limit deleting its row;
   - refusals by kind;
   - the Worker's log: nothing from a ring, no address;
   - nothing holding a wake address in the local observability store or in any file of state.

   Then it measures reply times (above) and prints them.
4. Starts the deploy build with the deploy configuration (placeholders filled locally) and checks it registers,
   rings, limits by the deploy numbers and ignores the test headers (`tests/deploy_build.rs`).

**The test hooks** (the `test-hooks` feature, only in `wrangler.local.toml`'s build):
- `wake-test-namespace` gives a request its own shards, tally, pause and source.
- `wake-test-config` gives it its own limits.
- `wake-test-now` gives it its own time.
- Each ring's answer carries `wake-test-work`, the work done before answering.
- `/test/sweep` runs a shard's alarm work as if at a given time.
- `/test/limit-rows` counts a source limit's rows.

## Files

| File | What |
|---|---|
| `src/lib.rs` | The front: the three requests |
| `src/shard.rs` | The registrations' Durable Object, which also sends the pushes |
| `src/tally.rs` | The count across every shard |
| `src/limit.rs` | The per-source limits' Durable Object |
| `src/apns.rs` | The provider token, the push, Apple's answers, retries and the pause |
| `src/push.rs` | Sending by platform; the FCM stub |
| `src/ids.rs`, `src/bucket.rs`, `src/config.rs`, `src/store.rs` | Wake ids and shards; the rate limit; the limits; SQLite and alarms |
| `wrangler.toml`, `wrangler.staging.toml` | Deploy configurations for distinct environments. `wrangler.local.toml` is for check.sh |
| `DEPLOY.md` | Configuration and verification for operators |
