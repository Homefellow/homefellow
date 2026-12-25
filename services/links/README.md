# Host an invitation page

The Riveras can share a code or scan it directly. The page is optional. It lets someone
with a web link open the app or copy a code for later, even if the app is absent.
The browser preview uses simulated devices within one browser profile. It cannot
redeem a real invitation.

## Generate a site

Use the same profile for the static files and the [native builds](../../docs/independent-builds.md).
Replace the fictional host, scheme, signed Apple app identifiers, Android application ID and
SHA-256 certificate fingerprints in a copy of [example.json](example.json).
Each operator needs control of their domain and the corresponding signing setup.
No private signing material goes into this file.

Run from the repository root with Python 3.11+ and Node 24.

```sh
python3 -IB services/links/test_links.py
out=$(mktemp -d)
python3 -IB services/links/build.py services/links/example.json "$out/site"
```

Serve the generated directory over HTTPS. Keep both association files at the origin root.
For example, a Caddy site with the output installed at `/srv/links` can use

```caddy
join.example.org {
    root * /srv/links
    @association path /.well-known/apple-app-site-association /.well-known/assetlinks.json
    header @association Content-Type application/json
    header Referrer-Policy no-referrer
    header Cache-Control no-store
    header X-Content-Type-Options nosniff
    rewrite /join /join/
    file_server
}
```

For legacy query invites, use a redirect that preserves the query or serve both paths
directly with a common base path for the page script. New links use
`https://join.example.org/join/#hf1-…`. The code after the hash stays in the browser.
The page also reads one older `?invite=` value. That value reaches the HTTP server.
Exclude invite URLs and query strings from logs, analytics and error reporting.
Do not add third-party scripts or redirects to a store. A code is private.
The app and the mailbox decide whether an invitation is valid and unused.

## Test locally

With the [Rust prerequisites](../../CONTRIBUTING.md#first-check-from-a-fresh-clone),
Python and Node, run two CLI clients and a disposable loopback mailbox. This test generates
its own Riveras site, passes an invite through the module, checks an offline edit, restarts
the clients, repeats sync, rejects a second redemption and exercises recovery.

```sh
cargo build --locked -p homefellow-cli -p homefellow-mailbox
python3 -IB tools/harness/independent.py "${CARGO_TARGET_DIR:-target}/debug"
```

To check the page separately in Chromium and WebKit, use the example site
generated above in the same shell. Install the locked browser dependencies
and Playwright engines if needed. You can skip building the browser client.

```sh
(cd apps/web && npm ci && npx playwright install chromium webkit)
node services/links/browser.mjs "$out/site"
```

Before relying on app links, check both association files return JSON directly, try both
join paths with a real signed install and with no app installed, and verify cancellation,
copy, return after installation and a spent code. Test that the fragment survives redirects.
Static file and CLI checks cannot establish device behavior.
