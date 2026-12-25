# homefellow-commands

Native [UniFFI](../ffi/README.md) and the [browser WASI adapter](../../apps/web/src)
use this crate for the V1 command vocabulary, session checks, journal and common
handlers. Household rules and application of writes belong in
[core](../core/README.md). There is no network transport or inference runtime
in this crate.

- [catalog.rs](src/catalog.rs) names native operations, queue, app gate, maximum
  effect and access. [policy.rs](src/policy.rs) covers browser operations and
  differences. [session.rs](src/session.rs) checks access and handles delivery.
- [journal.rs](src/journal.rs) and [delivery.rs](src/delivery.rs) handle durable
  request ownership, replies and interrupted visit saves. A delivery token and
  the saved entry used for Undo have different purposes.
- [error.rs](src/error.rs) defines refusal codes. The
  [compiled declarations](examples/contract/boundary) describe request, success,
  ownership, retry and presence rules. Keep omission distinct from null.
- [contract.json](contract.json) and [operations.json](operations.json) are
  generated. They connect the common types and the actual client projections.
  The [wire guide](../../docs/ffi.md) covers differences between adapters.

Use [the contributor walkthrough](../../CONTRIBUTING.md#change-an-appliance-reminder)
to edit a rule and regenerate consumers. Exercise typed behavior here,
real JSON exchange in `crates/ffi/tests` and WASI, convergence in `crates/sim`
and view behavior with the [installed clients](../../docs/clients.md#installed-checks).
