# ADR 010 · Preserve a chore earning across person merges

**Accepted.** Updated readers advertise rules 1001. The previous CLI could
advertise every value from 1 to 1000, so 1001 is the first safe requirement.
Rules 2 through 1000 remain reserved. No protocol, schema or encryption
change is needed. See [compatibility](../compatibility.md#chore-earnings-and-device-rules).

## Why V1 cannot prove the origin

A tick's ID includes the child, chore and day. [Merging people](../schema.md#entity) retires
the old tick and adds a tick for the survivor unless there is one already. [Balances](../../crates/core/src/chores.rs)
use the winning `gone = false` entry's effective clock. Moving three stars after a three-star
redemption makes the redemption hit the zero floor before the earning. The same three stars
become available again. Undo of the original earning also leaves the copy standing.

V1 gives the destination add and source removal the same edit ID. Neither names the
source **add entry**. Two phones can tick the same source row on opposite sides of a reset.
The later add can reach the merging phone after the merge, then sort immediately before the
removal. The final log cannot tell which add the writer saw. Even a single candidate today
doesn't prove a transfer. An ordinary edit can write the same lines, and entries can arrive late.
A retick always writes `gone = false` but can omit unchanged stars, so the winning `stars` line
doesn't identify the earning either. Dates, authors and the departure reason supply no proof.

**Leave old edits alone.** No automatic backfill, synthetic credits, debits or global person redirects.
Keep the zero floor so offline redemptions and stars taken back cannot create debt.

## Rule for new writes

1. Under the writer lock, read the live source tick and the winner of its `gone` line.
   Require a genuine earning or a verified chain ending at one. A source already copied by an
   unproven legacy edit needs review before moving it again. When the survivor already has that
   chore and day ticked, keep its add, stars and replay position. Retire the source without a credit.
2. Otherwise bind each destination add to exactly one source row and source add ID in the same
   signed merge entry. Key the evidence by **merge entry ID and destination row ID**. Several
   ticks can move at once. Include the chore, day, both children and earned amount so validation
   can check the derived row IDs and the source values even after sparse edits. The containing
   log entry supplies the merge ID. A later retick reuses the row ID with a fresh add ID.
3. Write the entire edit through [`save_needing_with`](../../crates/core/src/save.rs) with its delivery
   token and a new rules requirement. A new optional column alone lets a V1 peer apply the move
   and count spent stars. A local-only mapping would be lost on another device or a rebuild.
4. Start replay at the destination's winning live add. A genuine tick supersedes any earlier
   transfer for that row. For a transfer require its source removal to win and the named add
   to be the immediately preceding standing change of that source's `gone` line under the
   [normal order](../formats.md#7-which-change-wins). Validate the tuple, amount and evidence
   at every step. Follow earlier transfers to the original earning. Reject cycles, conflicting
   bindings or reuse of an origin for multiple credits. Missing, waiting, held, ignored,
   superseded, taken-back or invalid evidence gives no spendable credit. Reevaluate from the
   log as entries, stamps and Undo arrive. Never fall back to the transfer's clock.
5. Replay the earning once for the survivor and once for the family at the original effective
   clock, including mailbox correction. Replay each reset against its own recipient as today.
   Keep the destination add as the chart's attribution and review key for taking back that tick.
   Undo of a merge restores the previous references. An authorized Undo of the earning removes
   credit through every move. Another person's Undo has no effect. A distinct late tick for the
   former child still counts toward the family alone on the chart.

## Reader

The `chores_done.earning_source` line is text containing a JSON object with
`source`, `source_add`, `from`, `into`, `chore`, `on` and `stars`. IDs and dates
use their V1 text forms. The line travels in the edit's existing change list and
needs no new projection column. Read the value from the winning add **entry**,
even if a different edit won that marker line. A V1 add carrying this reserved
marker gets no credit on the new reader. Old readers would ignore the marker,
so attaching it to an ungated write is unsafe.

The merge uses `needs = 1001`. [Replay](../../crates/core/src/chores/earnings.rs) checks
the whole binding set, the departure and the corresponding adds and removals.
Only a single pair of people can appear in that set. A source has just one
winning removal and can feed only one destination in that edit. Following the
standing predecessors therefore cannot fork an earning. Invalid evidence
withholds the destination credit. It never erases a standing source earning.

## Evidence and release gate

Run the [fixtures](../../crates/core/src/tests/lists_chores/merge_stars.rs) with
`cargo test --locked -j 4 -p homefellow-core --features agent --lib merge_stars`.
They run rules 1 and 1001 on independent stores. The current writer uses
the existing writer lock, permission checks and save token. When it retires
any live source tick the entire merge needs 1001. Other merges still need 1.
A copied tick includes complete destination fields even for a previously
removed row. An existing destination tick keeps its own position. It
requires no transfer and no proof of the source.

A legacy edit with no proof of its source keeps its earlier replay. A move
that would copy it returns `chore_origin_unknown` before saving any part
of the merge or consuming the store token. The command journal can replay
that refusal for the same delivery ID. Sync first and review the chart.
A grown-up can take back an incorrect tick. A corrected request uses a
new delivery ID. No update guesses a missing origin.

The cases check the actual balance and chart after delivery, restart and rebuild.
They exercise several moves in one edit, stamped and reversed delivery, a missing
origin, conflicting bindings, late competing adds, chains, Undo, reticks and
confirmation of the next reward.

| History | Child | Family |
| --- | --- | --- |
| Earn three, child redeems, move to empty record | 0 | 3 |
| Earn three, family redeems, move to empty record | 3 | 0 |
| Same chore and day, family redeems between ticks, destination first | 3 | 0 |
| Same collision, destination second | 3 | 3 |
| Earn three, move twice, author undoes earning | 0 | 0 |
| Child redeems three, take back tick, retick that day | 3 | 3 |

A rules-1 store holds the entire merge, including its assignment and goal changes.
Reopening with rules 1001 releases it, even when Undo arrived while it was
held. Older peers can still make the old unproven moves themselves.

Run `cargo test --locked -p homefellow-sim --test all merge_stars` for the
[encrypted exchange](../../crates/sim/tests/all/merge_stars.rs). A second
device receives the merge through the mailbox and opens it after upgrade.
After the mailbox prunes acknowledged history, a replacement device recovers
with the household's words and loads a backup from the second device. It
holds the same edit until upgrade, imports the same file again, rebuilds
and takes back the original earning. All three devices must agree.

**Verification before release.** Verify released readers on the chart,
confirmation, sync, Undo and recovery paths. A previous peer must retain
pre-merge state until upgrade. A previous binary must refuse the upgraded
database under the [downgrade check](../compatibility.md#reproduce).
Recover by updating forward.
