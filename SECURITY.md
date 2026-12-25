# Security Policy

Household data, photos, backups and sync bundles are sealed on the device
before reaching a mailbox or relay. A home node is a household device.
An optional integration can receive data a household chooses to share.
Include the enabled path and the acting role in a private report.

## Security Model Overview

- **End-to-end encryption:** Household log entries, files, copies, and backups are sealed with authenticated
  encryption (`XChaCha20-Poly1305`) using household keys generated and held only on member devices. Every device
  signs its requests and bundles with an `Ed25519` keypair and receives new household keys sealed to its
  `X25519` public key.
- **Delivery services.** Household content stays sealed. The
  [mailbox](services/mailbox/README.md) and [pairing relay](services/relay/README.md)
  process delivery metadata such as routing, timing and size. Services also
  use rate limits. The optional [wake relay](services/wake/README.md)
  stores push registration details.
- **Side-by-side pairing (`crates/near`):** Uses ephemeral per-session iroh keys with a secret-bound
  HMAC-SHA256 knock (`homefellow/near/2`) and a 6-digit visual confirmation code verified by a grown-up before
  admitting a new device.
- Removing a device rotates the household key in a signed membership change
  sealed to remaining devices and the household recovery key. A removed
  device can retain data it already received.
- **Local key custody:** iOS/iPadOS stores keys in the iOS Keychain; Android wraps key files with AES-256-GCM
  under a non-exportable Android Keystore key. The file key store (`FileKeyStore`) is gated behind
  non-production Cargo features. Verify its absence in each mobile release build.
- Household sync excludes Ask's local chat history and model settings.
  Saved edits sync like other household changes. When someone uses
  [Ask through a hub](docs/clients.md#ask-through-a-home-hub), the hub can
  send the question, earlier turns, household names and lookup results to
  [its configured model endpoint](docs/home-node.md), including a remote
  HTTPS service.
- The [browser lab](apps/web/README.md) uses fictional fixtures and
  simulated devices in the same browser storage. Never paste household
  data, credentials or a real recovery code into a preview or bug report.

See [docs/sync.md](docs/sync.md) and [docs/formats.md](docs/formats.md) for the exact cryptographic formats and
threat model.

## Reporting a Vulnerability

**Please do not report security vulnerabilities through public GitHub issues.**

Email **security@homefellow.org** with a brief description. If the repository
offers private vulnerability reporting, you can also use that channel.
Keep sensitive details out of public discussions and pull requests.

Use a minimal example with invented data. Keep recovery material, private
URLs, credentials, real records and raw logs out of the report. Include the following.

- A description of the vulnerability and its potential impact.
- Affected components (e.g., `crates/protocol`, `crates/core`, `apps/ios`, `apps/android`, `services/mailbox`,
  `services/wake`, `services/relay`).
- Steps to reproduce, proof-of-concept input, or a failing test case.

Please allow time to investigate and coordinate disclosure privately.
