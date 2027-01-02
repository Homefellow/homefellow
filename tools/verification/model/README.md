# Can a late tick survive Undo?

Sam marks “Walk Biscuit” done on a phone. After seeing that tick on a
tablet, Sam can undo it offline. Jo may independently tick the same task.
What if Jo’s tablet also tries to undo Sam’s tick? What if either Undo
arrives at a third device before the tick itself?

## Run from the repository root

With the pinned Rust toolchain and the workspace dependencies cached, run

```sh
cargo test --locked --offline -p homefellow-sim --test undo_model -- --nocapture
```

This runs three tests, including the SQLite replay. To run just the two
model tests with the Rust standard library, use

```sh
mkdir -p target
rustc --edition=2021 --test tools/verification/model/undo.rs -o target/undo-model
target/undo-model --nocapture
```

## What the search covers

[The model](undo.rs) starts after all four devices have the same open,
non-repeating to-do. There are four possible log entries on one date.
Sam's phone creates `SamTick`, Sam's tablet creates `SamUndo` naming
`SamTick`, Jo's phone creates `JoTick` and Jo's tablet creates
`JoUndoesSam` naming `SamTick`. Each device authors at most one
new entry, so a missing earlier entry from the same device cannot block
application. Each tablet must receive Sam's tick before creating Undo.
Both Undos are recorded. Only the author of the original tick can
take it back.

Each `Step(device, change)` at the origin saves locally or retries with
the same token. On a peer it delivers a previously created entry or
redelivers its exact ID. A local save needs no connection. Delaying any
delivery models disconnection. The search allows every order at the
[`Store::receive` boundary](../../../crates/core/src/sync.rs), including
orders beyond an ordinary in-order mailbox collection.

Each device records four log membership bits and two visible tick bits.
After each step the checker compares the incremental update with the
[Undo rules](../../../docs/sync.md#6-undo) applied to the whole local log.

- Only the named entry may be added. A retry must leave the replica unchanged.
- Sam's tick must be visible exactly when present without its Undo.
- Jo's tick must be visible exactly when present. Equal logs therefore
  imply equal visible ticks, including after all deliveries.

Breadth-first search runs to a fixed point. At most sixteen steps can add
entries across the four devices. Repeats can occur arbitrarily often.
The checker tests every enabled edge before skipping previously visited
states, so even a retry that changes the result is checked.

## Results and counterexamples

The normal model passed **1,809 reachable states and 25,722 transitions**,
including 17,160 retries and duplicate deliveries. Four deliberate changes
to the model failed. The search prints a shortest
trace for each and fails the test if a broken rule passes.

The shortest failure for `IgnoreAuthor` takes three steps. Sam ticks,
Jo's tablet receives the tick, then Jo tries to undo it. The broken
rule removes Sam's tick.

The other three traces start with Sam ticking on the phone, the tablet
receiving that tick and Sam pressing Undo on the tablet.

| Broken rule | Step 4 | Step 5 | Violation |
| --- | --- | --- | --- |
| `ForgetEarlyUndo` | Jo receives Undo | Jo receives Sam's tick | Sam's tick appears |
| `RepeatUndoneSave` | Sam's phone receives Undo | The phone retries its original save | Sam's tick returns |
| `UndoBoth` | Jo ticks | Jo receives Undo | Jo's tick disappears |

[The implementation test](../../../crates/sim/tests/undo_model.rs) passed
**188 distinct local transitions**. It takes one shortest path per
combination of destination, local state and change. Each replay uses
four fresh SQLite stores, [`tick`](../../../crates/core/src/todos.rs),
[`undo_with`](../../../crates/core/src/save.rs) and actual received entries.
It checks receipts, authors, log membership and the visible tick rows,
then delivers every saved entry to everyone. It checks the final visible
rows against the original actions and compares all four snapshots.

Exhaustiveness applies to the finite model. The replay samples one
history per local transition. This leaves other SQLite histories, crashes,
membership changes, transport, clock conflicts and eventual delivery
outside the claim.
