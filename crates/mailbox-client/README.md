# homefellow-mailbox-client (`crates/mailbox-client/`)

Blocking HTTP and HTTPS client implementing `homefellow_protocol::Mailbox` for talking to a Homefellow mailbox
server (`crates/mailbox` or `services/mailbox/`).

## Design

- **No async runtime required:** Uses `ureq 3` with blocking I/O and explicit timeouts, keeping the client simple
  and lightweight inside `crates/core` and `crates/cli`.
- **Platform-appropriate TLS:**
  - On Apple platforms (`target_vendor = "apple"`): uses Apple's Security framework (`native-tls-no-default`) for
    minimal binary size and system trust-store integration.
  - On Linux and Android (`not(target_vendor = "apple")`): uses `rustls` with `ring` and Mozilla root certificates.
- **No silent redirects:** Refuses unexpected HTTP redirects and maps transport failures, rate limits
  (`wait_until`), and protocol refusals cleanly into `homefellow_protocol::MailboxError`.

## Testing

```sh
# Unit tests (no network)
cargo test -p homefellow-mailbox-client

# Wrangler HTTPS/HTTP integration tests (invoked by services/mailbox/check.sh)
services/mailbox/check.sh
```
