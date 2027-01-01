# One grocery trip on two devices

Sam adds Pears and Jo adds Milk while both devices are offline. After the
mailbox accepts Sam’s send, the reply never arrives. Jo must see Pears
before Sam retries. Jo’s Undo cannot remove Sam’s item. Sam’s own Undo
works offline, and retrying the original Add must leave just Jo’s Milk on
both devices after sync.

Use `scripts/test.sh verify --path tools/verification/scenarios/groceries.json`
to run all three clients with a fresh browser build. The ordinary Rust workspace
tests, `scripts/test-household.sh quick` and `scripts/test.sh browser` also
exercise their respective runners with the builds they already produce.

## Run the simulator and CLI checks

From the repository root, use the [Rust setup](../../../CONTRIBUTING.md#first-check-from-a-fresh-clone)
and Python 3.11+ on Linux or macOS. With locked dependencies cached, run

```sh
cargo test --locked --offline -p homefellow-sim --test grocery_scenario
cargo build --locked --offline -p homefellow-cli -p homefellow-mailbox
python3 -IB tools/verification/scenarios/groceries.py -v
```

Keep the same `CARGO_TARGET_DIR` for the build and Python, or leave it unset
for `target/debug`. Use the default simulator mailbox. Both tests create
fresh temporary stores and exercise the same [seven checkpoints](groceries.json).
Expect four Rust tests and two Python tests. One test checks the complete trip. A second
test removes each retry in turn, both retries together, then the whole
checkpoint for Jo’s Undo. Both runners must reject each incomplete trip.
Both runners change two expectations in memory and must catch each error
at the right checkpoint. Rust replays the modified trips separately. Python
uses the same observations from the live clients for both comparisons.

- After reopening without a reply, Sam still has one pending change. The
  test deliberately expects zero.
- At the final retry after Undo, Jo’s device credits Jo for Milk. The test
  deliberately expects Sam.

Earlier failures, missing binaries and a missed interruption fail the run.

The [Rust test](../../../crates/sim/tests/grocery_scenario.rs) drives two
SQLite stores through the simulator and an in-process mailbox. Its wire
drops the send reply and it reopens the sender. The [Python test](groceries.py)
drives separate CLI processes through the native command interface and an
HTTP mailbox on loopback. The [existing fixture](../../harness/fixtures.py)
holds the successful send reply until the test kills the sender. The test
then restarts that CLI with its original store.
Both runners share Homefellow’s Rust rules. Neither exercises browser,
installed app, real phone, or UI behavior.

## Replay the seven checkpoints through browser WebAssembly

Follow the [browser setup](../../../apps/web/README.md#run-it) through
`npm run build`. Skip the server. From the repository root, run

```sh
node tools/verification/scenarios/browser.mjs
```

The [Node runner](browser.mjs) verifies the current build and drives the
browser command interface. Each device has a separate WebAssembly instance.
Detaching the mailbox forces offline sync to fail. To model a lost reply,
the runner keeps the mailbox after delivery and restores Sam’s device from
its pre-sync snapshot. Jo must receive Pears before Sam retries. The runner
checks both receipts, both Undo targets and both devices at every checkpoint.
Each run also rejects an empty trip, either or both missing retries, a
missing Jo Undo checkpoint and the two wrong expectations above.

This covers recovery from persisted browser state. The simulator and CLI
exercise the actual interrupted send. The browser compares the final
household and list views because the full snapshot hash is CLI-only.
The Node run does not exercise a browser UI or IndexedDB.

## Reading the scenario or adding another runner

Start with two personal devices in one fresh Rivera household, Lists
enabled, synced and empty. Bind Sam and Jo to their actual person IDs.
Run each `actions` array in order. The first two fields are the operation
and the device. Only sync the named device after setup.

Require separate checkpoints in this order for Sam’s first retry, Jo’s
attempt to undo Sam’s add, Sam’s own Undo and Sam’s second retry. Skipping
a retry or Jo’s attempt leaves the same items on screen. Comparing the
lists alone would miss that loss of coverage.

| Operation | Required behavior |
| --- | --- |
| `offline`, `try_offline_sync` | Disconnect, or attempt sync and require an offline result. |
| `add` | Use the third field as grocery text. Keep the request, delivery ID, item ID and entry for this device’s one add. |
| `lose_reply_and_reopen` | Reconnect and interrupt one accepted send before the sender sees its reply. Reopen the same store without syncing. |
| `sync` | Reconnect and catch up successfully. |
| `retry_add` | Replay the same request and delivery ID. Require a repeat receipt with the original item ID and entry. |
| `undo` | Target the add entry of the person in the third field. Check the returned target. Only the original author’s Undo changes the list. |

Compare both devices with `expect` at every checkpoint. Check the exact
unsent count and the entire unticked list, sorted by text and author,
keeping duplicates. Map each row’s recorded person ID to the fixture name.
Require no ticked rows and matching final household snapshots. A client
that cannot expose a receipt, cut the connection or inspect a checkpoint
should report that gap. Keep its partial coverage separate.
