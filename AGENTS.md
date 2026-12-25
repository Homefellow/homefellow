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

Local development and offline tests need no release approval. For pushes,
merges, signing, uploads, deployments, private access and settings changes,
use the authorization already given for the action, repository and destination.
Respect narrower task limits. Group any missing permissions in one request.
[Release evidence](docs/qualification.md) grants no permission to distribute.
