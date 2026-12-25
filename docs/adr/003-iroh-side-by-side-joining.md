# ADR 003: Cross-Platform Side-by-Side Joining Over iroh

**Status:** Accepted

## Context

When adding a new phone, iPad, Android tablet, or shared Family Screen, the smoothest onboarding flow is **reverse
joining**: the new device displays a QR code, an existing grown-up's phone scans it, asks "Whose is this?" (a
person or "The household's, shared"), confirms a 6-digit visual code, and transfers the sealed household copy and
photos directly.

An earlier iOS-only approach used Bonjour + AWDL + TLS 1.2 PSK (`hfnear1:`). Extending that to Android had two
major problems:
- Android's platform TLS (Conscrypt) deprecated `PskKeyManager` and lacks TLS 1.3 PSK, requiring a second bundled
  TLS stack.
- Android lacks AWDL, and many kitchen tablets/frames sit on guest Wi-Fi networks that block mDNS/multicast or
  client-to-client LAN traffic.

We evaluated three options:
- **A. Bonjour + TLS-PSK on Android:** fragile across guest Wi-Fi and requires an extra TLS stack.
- **B. Mailbox meeting place:** works everywhere, but pushes up to 1 GB household copies through the mailbox and
  adds unsigned mailbox endpoints.
- **C. Direct QUIC over iroh with Homefellow's relay as fallback.**

## Decision

Native side-by-side joining uses [iroh](../../crates/near/README.md)
with relay fallback when available. The [browser preview](../../apps/web/README.md)
simulates the exchange in one profile. It does not open an iroh connection.

### Wire & Security Design

- **Ephemeral session identity:** Each pairing session generates a fresh Ed25519 iroh keypair that is discarded
  when pairing ends and never linked to permanent household or device identity.
- **No third-party discovery:** The QR code (`hfnear2:` + base64url compact JSON) carries the ephemeral public key
  (`k`), a 16-byte random session secret (`s`), direct LAN `ip:port` hints (`a`), and the relay URL (`r`). iroh's
  public n0 discovery servers are never queried.
- **Pre-hello knock:** On ALPN `homefellow/near/2`, the dialer must immediately send
  `HMAC-SHA256(secret, "homefellow/v1/near/knock\n" || dialer_iroh_id || listener_iroh_id)` and receive a `0x00`
  acknowledgement before `hello` is exchanged. Unsolicited or idle connections are dropped silently without
  revealing anything.
- **Human verification:** Both devices derive and display a 6-digit confirmation code bound to the `hello`,
  session secret, and member nonce before a grown-up admits the device.
- **Shared framing (`crates/near`):** A single 7-frame protocol carries JSON control messages (`hello`, `nonce`,
  `invite`, `no`) and resumable SHA-256-verified household copy and photo transfers, exposed to Swift and Kotlin
  through `crates/ffi` (UniFFI).

## Consequences

- **One code path for all platforms:** iOS ↔ iOS, iOS ↔ Android, and Android ↔ Android all run the same Rust
  transport and state machine.
- **Network reachability.** The transport tries a direct path. A reachable
  [relay](../../services/relay/README.md) can carry sealed traffic when
  direct connections fail.
- **No large copies on the mailbox:** Side-by-side onboarding transfers the full household database and photos
  without touching the mailbox's storage or bandwidth limits.
- The [home hub](../home-node.md#away-from-home) can also use iroh for remote access.
