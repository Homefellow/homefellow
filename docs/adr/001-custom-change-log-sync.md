# ADR 001: Custom Cell-Level Change Log Sync & Single-File Privacy Model

**Status:** Accepted

## Context

Homefellow runs on multiple family devices (phones, tablets, shared kitchen screens, and optionally an always-on
home node) that must stay in step offline and online without a central server reading household data.

We evaluated three ways to synchronize the household SQLite database across devices:

1. **Page-level replication.** A single primary writer would prevent
   independent changes while two phones are offline.
2. **Database-level cell replication.** The household also needs a
   record of authorship, earlier values and changes awaiting a newer
   reader. An extension would still require application-level rules.
3. **Application-level change log (`log` and `change` tables)** owned by the Rust core (`crates/core`).

## Decision

### 1. Custom cell-level `log` and `change` tables in `crates/core`

Household changes enter through `Store::save` or `save_membership`. The core validates against declarative table schemas
(`crates/core/src/schema.rs`), writes a `log` entry (author, device, HLC timestamp, entry kind, per-device
sequence number) and one `change` row per modified column or atomic column group, updates the materialized SQLite
tables in the same transaction, and queues the entry for sealed delivery.

- **Day-to-day performance:** Incoming changes update individual cells in place by comparing against a `winner`
  lookup table; nothing is replayed in normal operation. New devices load a sealed household copy plus recent
  deltas.
- **Verifiability:** `Store::rebuild` replays `log` and `change` from scratch into a fresh database; simulation
  tests (`crates/sim`) verify that multi-device runs converge to identical snapshots and match their rebuilds.
- **History & provenance:** Every cell retains who or what set it (person, calendar, or rule), when, and prior
  values.
- **Forward compatibility:** Entries requiring a newer `rules_version` are stored whole in a `held` table and
  applied automatically once the device upgrades.
- **Zero third-party sync dependency:** No external SQLite extension or vendor lock-in.

### 2. Single SQLite file with shared vs. device-local tables

All tables live in one SQLite file (`household.sqlite`), with each table explicitly classified as either **shared**
(synced via `log`/`change`) or **device-local** (never synced — e.g., Ask chat threads, chosen Ask model,
scheduled local notifications, local calendar read cursors).

- Avoids managing, backing up, and migrating two separate database files per device.
- Device-local tables stay out of household sync. A question sent to a
  [home hub](../clients.md#ask-through-a-home-hub) can include earlier turns.

- Shared tables remain clean and self-contained for snapshots, copies, and backups.

## Consequences

- **We own convergence testing:** `crates/core` and `crates/sim` include randomized convergence tests, fuzz tests
  against an oracle, and multi-device rough-network simulations.
- New shared tables need explicit schema, replay, access and Undo tests.
  Hiding fields in a view alone cannot provide device-level confidentiality.
  See [sync](../sync.md) and [compatibility](../compatibility.md).
