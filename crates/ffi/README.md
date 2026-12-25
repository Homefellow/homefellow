# homefellow-ffi (`crates/ffi/`)

UniFFI bridge to shared [commands](../commands/README.md) and native operations for Swift, Kotlin and the CLI.

## Design

The bridge has four responsibilities.

- **Lifecycle:** `open_with_keychain(folder, keychain, transport)` (mobile apps) and `open(folder)` (only when
  compiled with the `file-keys` feature for `crates/cli` and tests).
- **Single command dispatch:** `command(handle, json) -> json`, routing shared household reads and writes to
  `crates/commands`. Native sync, pairing, the Ask runtime and device-specific operations stay here.
- **Platform callbacks:** `Keychain` (get/put/delete secrets in iOS Keychain or Android Keystore) and `Transport`
  (platform HTTP/HTTPS POST for the mailbox).
- **Idempotency (`commands.sqlite`):** Uses the shared journal to check request identity and
  ownership. Household saves carry the ID through the store. See the
  [retry rules](../../docs/ffi.md) for saved receipts and interrupted visits.

## Cargo Features

| Feature | Default | Purpose |
|---|---|---|
| `file-keys` | Yes (host/tests) | Enables `FileKeyStore` for `crates/cli` and tests. **Disabled (`--no-default-features`) on all iOS and Android builds** and verified absent from mobile binaries |
| `bindgen` | No | Builds the `uniffi-bindgen` binary used by `apps/ios/build.sh` and `apps/android/scripts/build-core.sh` |
| `ask-agent` | No | Enables Ask agent with rustls TLS (used by 32-bit Android `armeabi-v7a`) |
| `ask-local` | No | Enables `ask-agent` + on-device `llama.cpp` (used by 64-bit Android `arm64-v8a` / `x86_64`; iOS enables local Ask directly in `crates/core`) |

## Testing & Reference

```sh
cargo test --locked -p homefellow-ffi
```

Every JSON command, its fields, reply shape, and error codes (`../commands/src/error.rs`) are documented in
[`docs/ffi.md`](../../docs/ffi.md).
