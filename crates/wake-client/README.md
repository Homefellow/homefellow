# homefellow-wake-client (`crates/wake-client/`)

Shared wire types, URL validation, and a fire-and-forget HTTP ringing helper for Homefellow's zero-content wake
relay (`services/wake/`).

Used by three layers:
- **`services/wake/`** (compiled for `wasm32-unknown-unknown` with `default-features = false`): shares request,
  registration, and validation shapes without pulling in an HTTP client.
- **`services/mailbox/`** (WASM, `default-features = false`): validates wake relay origins and wake URLs before
  calling `fetch`.
- **`crates/mailbox` & `crates/core`** (native, default `client` feature): calls `ring()` to send a best-effort
  empty `POST` to a device's unguessable wake URL whenever new bundles arrive.

## Cargo Features

| Feature | Default | Purpose |
|---|---|---|
| `client` | Yes | Enables blocking `ring()` via `ureq 3` (Apple Security framework on Apple targets; `rustls` elsewhere). Disabled on WebAssembly Workers |

## Testing

```sh
cargo test -p homefellow-wake-client
```
