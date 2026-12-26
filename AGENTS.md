# Working on Homefellow

Homefellow is a free, local-first app for families. A phone is enough.
Make everyday tasks easy to understand, accessible and dependable offline.

- Keep household content encrypted end to end through mailboxes and relays.
  Enforce access in Rust, including on shared screens. Use fictional households
  and keep secrets, personal data and recovery material out of Git and reports.
- Route household writes through `Store::save` or `save_membership`. Preserve
  who made each change. For [sync](docs/sync.md) changes, check retries, Undo
  and what a second device sees after reconnecting.
- Keep unknown and none distinct. Never infer facts from names or demographics.
  [Ask](docs/architecture.md#ask) uses structured tools and guidance. Preserve
  consent checks. Don't parse questions to choose actions or rewrite model prose.

Use [the contributor guide](CONTRIBUTING.md) and `scripts/test.sh focus` to
choose relevant checks. Report failures and gaps. Isolate parallel edits and
stage only your own files. Treat feedback as local to the task unless the
maintainer explicitly gives it wider scope.

## Scope of authorization

Local development and offline tests need no release approval.

For work the owner assigns to a trusted agent in `Homefellow/homefellow`,
the agent may push task branches, open and update PRs, run CI and Nightly,
and merge through GitHub without asking again. Verify the destination,
use the public source history and keep checks on GitHub-hosted runners.
Merge only the exact up-to-date head after all required checks, including
CI Status, pass and review holds are resolved. Monitor main after merging
and report failures. Never push directly to main or bypass protection.

This permission excludes forks and outside submissions. Respect narrower
instructions. Signing, distribution, deployments, new destinations and
changes to credentials, access or protections need separate authorization.
[Release evidence](docs/qualification.md) grants no permission to distribute.
