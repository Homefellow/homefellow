# homefellow-near (`crates/near/`)

Cross-platform direct device-to-device pairing and resumable household transfer over **iroh** (`iroh 1.4.1`),
with Homefellow's blind relay (`https://relay.homefellow.org`) as fallback. See [ADR 003](../../docs/adr/003-iroh-side-by-side-joining.md)
and `docs/formats.md` section 16.

## How It Works

1. **Ephemeral session keys:** Each pairing session creates a fresh Ed25519 iroh keypair (`presets::Minimal`,
   `CaTlsConfig::embedded`, 2 s keep-alive, 15 s idle timeout) that is discarded when pairing ends.
2. **QR code (`src/code.rs`):** Encodes `hfnear2:` + base64url JSON containing the ephemeral public key (`k`), a
   16-byte random session secret (`s`), direct LAN `ip:port` hints (`a`), and the relay URL (`r`). iroh's public
   n0 discovery servers are never queried.
3. **Pre-hello knock (`src/lib.rs`):** On ALPN `homefellow/near/2`, the connecting device immediately sends
   `HMAC-SHA256(secret, "homefellow/v1/near/knock\n" || dialer_id || listener_id)` and waits for a `0x00` ack.
   Connections without the QR secret are dropped before `hello` is ever exchanged (bounded to 8 concurrent knocks
   with a 5 s timeout).
4. **Framed transfer (`src/wire.rs`):** A 7-frame binary protocol carries JSON control messages (`hello`, `nonce`,
   `invite`, `no`) and resumable, SHA-256-verified household copy and photo transfers with atomic temporary files.

## Modules

- `src/lib.rs` — Tokio runtime, iroh listener/dialer, knock handshake, session orchestration.
- `src/code.rs` — `NearCode` encoding/decoding, relay URL selection, QR matrix generation (`qrcode`).
- `src/wire.rs` — Frame codec, resumable file reader/writer, SHA-256 verification, temp-file cleanup.

## Testing

```sh
cargo test -p homefellow-near
```

Unit and integration tests exercise QR encoding, knock rejection, framing, resume-after-cut transfer, and
end-to-end pairing using in-process iroh test relays (no external network required).
