# ADR 008 · Ask lookups and reviewed changes

**Historical proposal, partly adopted.** The original seven-lookup design
predated the current [tool definitions](../../crates/core/src/ask/tools.rs).
The [Ask architecture](../architecture.md#ask) describes the implemented policy.

## Why separate a lookup from a change?

“Who’s Biscuit’s vet?” needs an answer. “Book Biscuit in on Friday”
might mean a calendar event or a reminder to call. The model can make a
plausible guess about the date or time. Grouping writes by domain limits
the number of tools and lets the app show exactly which record would change.
A draft gives the family a chance to catch a bad guess.

## What the clients use

The core offers eight lookups. Personal sessions can also use five
[proposal tools](../../crates/core/src/ask/proposals.rs) for the calendar,
tasks and chores, lists, home details and contacts. The hub’s tool set is
read-only. A shared screen does not get personal write tools.

The model chooses tools. The core checks structured arguments, access
and targets. Clients show action cards and send approved changes through
the same store as manual edits. The default requires review. Even with
automatic additions enabled, calendar events, edits and removals need
confirmation. Ambiguous targets can require clarification or review.

## What to check

- [Scripted tests](../../crates/core/src/ask/tests.rs) cover malformed
  event times and calendar confirmation even with an override.
- [Card exchanges](../../crates/ffi/tests/ask_cards.rs) exercise the adapter.
  [Client behavior](../clients.md#ask-card-review-and-undo) includes Undo.
- The [benchmark](../benchmark.md) evaluates outcomes under a recorded
  harness. A score alone cannot establish permissions or safe behavior.
  Tool-loading experiments and a particular model ranking are outside
  this decision.
