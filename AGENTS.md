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

Isolate parallel edits and stage only your own files. Treat feedback as local
to the task unless the maintainer explicitly gives it wider scope.

## Verify your work

1. In a trusted checkout, use [the contributor guide](CONTRIBUTING.md) and
   `scripts/test.sh focus` to see the PR impact. Inspect the local selection
   with `scripts/test.sh verify --plan`. Include `--base COMMIT` for earlier commits.
2. For behavior changes, use [independent QA](tools/verification/qa/README.md)
   when delegation is available and authorized. If installed, check
   `homefellow-autoqa status` before editing. Reuse the review for this task.
   If none started, give one reviewer the original request and a fictional
   setup. Ask for a counterexample. For fixes, keep the original intact until
   QA reproduces the bug. For features, QA can plan while you implement.
3. Check `scripts/test.sh verify --status` before starting a second
   [watcher](tools/verification/README.md). T3 may already have started one.
   Otherwise use `--watch` while editing or `--path FILE` for a one-off run.
   Confirm any failure alert against the current source. Run broader checks
   for unmapped files, missing devices and incomplete results. Recheck after
   edits. A local pass covers only its plan.
4. For a regression, reproduce it, add a check that catches the mistake and
   show the same check passing after repair. Review the [failure inbox](tools/verification/learning/README.md)
   before promoting a case. A green retry alone proves no repair.
5. Recheck QA on the exact candidate (`homefellow-autoqa check` for an automatic
   review). Report commands, outcomes, counterexamples
   and gaps. Keep logs and private evidence local. In T3, use the linked PR
   watch while awaiting checks or reviews. Investigate failures on the current
   head and record [confirmed defects](tools/verification/throughput/README.md).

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
