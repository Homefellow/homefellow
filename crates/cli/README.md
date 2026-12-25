# homefellow-cli (`crates/cli/`)

Command-line Homefellow device driving the exact same `crates/ffi` JSON command interface as the iOS and Android
apps. Intended for local testing, multi-device scripting, and seeding fixtures (such as
`apps/android/scripts/screen-shots.sh`).

> **Note:** `homefellow-cli` compiles `crates/ffi` with `file-keys` enabled (`FileKeyStore`), storing device keys
> as owner-only files inside the given state folder. It is a testing/development tool, not a production key store.

## Usage

Run a single JSON command against a device folder:

```sh
cargo run --release -p homefellow-cli -- /tmp/sam '{"do":"status"}'
```

Or stream newline-delimited JSON commands on `stdin` (prints one JSON reply per line on `stdout`):

```sh
printf '{"do":"ping"}\n{"do":"status"}\n' | cargo run --release -p homefellow-cli -- /tmp/sam
```

Exit codes: `0` on `"ok": true`, `1` on a command refusal (`"ok": false`), non-zero on usage or I/O errors.

## Testing

```sh
cargo test -p homefellow-cli
```

See [`tools/harness/README.md`](../../tools/harness/README.md) for the full list of supported JSON commands.
