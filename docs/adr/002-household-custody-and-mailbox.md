# ADR 002: Household Custody, Short-Queue Mailbox, Backups, and Waking

**Status:** Accepted

## Context

Homefellow's default experience must work for a family with nothing but phones, while minimizing what any hosted
infrastructure holds and keeping every hosted service optional.

Originally, a blind mailbox could accumulate the full history of a household and all its photos forever to serve
late-joining devices and disaster recovery. Even when end-to-end encrypted, holding indefinite copies increases
operational cost and long-term exposure: what infrastructure does not hold cannot leak.

## Decision

Separate **short-term transport and membership ordering** from **long-term household custody**:

1. **The mailbox is a short, bounded queue.**
   - Keeps sealed change bundles and photos only until every active member device has collected them (plus a short
     grace period, default 3 days), and never past a hard operator cap (default 30 days in the Worker configuration,
     configurable to unlimited on a family's own server).
   - Continues to hold the compact signed member list and sealed household keys needed to order joins and removals.
   - A device returning past the retention window receives `too_far_behind` and catches up via a sealed household
     copy rather than replaying infinite history from the mailbox.

2. **New and behind devices catch up from another device.**
   - **Side by side:** Direct transfer over iroh (`crates/near`, ADR 003) carries the copy directly. Membership still needs its normal checks.
   - **At a distance (asynchronous):** The joining/behind device requests a copy through the queue; the next family
     device to sync uploads a single sealed copy deleted on pickup or after 24 hours.

3. **Backups live with the family, not on Homefellow's servers.**
   - A sealed backup needs recovery material. Recovery words alone cannot
     recreate records if all copies are lost. Clients differ in how they
     store keys and export files. See [recovery and backups](../sync.md).
   - Loading a backup merges its history with the copy already on the device.

4. **Waking phones is a separate, optional, zero-content relay (`services/wake/`).**
   - APNs requires publisher credentials. Running a mailbox alone does
     not let it send pushes to the app.
   - A standalone wake relay translates an unguessable URL (`POST /w/<id>`) into an empty background push, knowing
     neither the household contents nor what changed.
   - Any mailbox (hosted or self-hosted) can ring the relay, or families can turn waking off completely and rely
     on foreground/background catch-up.

5. **Self-hosting uses the exact same protocol.**
   - A family can run an always-on home node first as an ordinary member device (providing scheduled backups,
     a source for copies and an optional model), and optionally as their own mailbox server (`crates/mailbox`)
     so zero hosted Homefellow services are required.

## Consequences

- Queue limits constrain storage. Slow peers can need a fresh copy.
- Removing a device cannot erase records it already received.
- A household with a single device needs a separate recoverable backup
  to survive loss of that device. See the [mailbox](../../crates/mailbox/README.md)
  and [optional home node](../home-node.md).
