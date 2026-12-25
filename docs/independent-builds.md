# Native builds for an independent operator

Use an independent build when the Riveras need to **start and recover** a home
on your mailbox. The regular release apps can join a self-hosted HTTPS mailbox
by invite code. Joining does not change the release build’s default for a new
home or recovery by words. Official HTTPS associations belong to the official
apps. Dev and Nightly have their own restrictions.

## Generate the patch

Start at the root of a **clean, disposable checkout** at the revision you will
build. Use Python 3.11+ and Git. The generator reads two JSON files, writes a
new private patch outside the checkout and leaves the source unchanged.
This example only checks the fictional Riveras settings.

```sh
python3 -IB scripts/test_independent_native.py
work=$(mktemp -d)
python3 -IB scripts/independent_native.py services/links/example.json \
  apps/apple/independent.example.json --output "$work/native.patch"
git apply --check "$work/native.patch"
git apply --stat "$work/native.patch"
```

For your own build, copy the [links profile](../services/links/example.json)
and [service settings](../apps/apple/independent.example.json) outside Git.
Use only public identifiers and addresses. Keep signing material, operator
configuration and the patch out of version control. Repeat the generator
command with those inputs and a new output path. Review the diff, then apply
it in the disposable checkout with `git apply "$work/native.patch"` using your
own patch path. Regenerate from a clean revision for each upgrade.

Use the **same links profile** to [build the static files](../services/links/)
if you offer HTTPS invitations. Choose an exact lowercase DNS host, a unique
lowercase app scheme, one Apple app ID shared by iOS and macOS
(`TEAMID.bundle.id` with the ten-character team ID as the app ID prefix),
the installed Android application ID and its signing certificate SHA-256
fingerprints. Use the app signing certificate for store-delivered copies.
The generator checks the format. The operator must check actual signatures
and control of the host.

The app shares and draws `riveras://join?invite=…` with the example settings.
QR, paste and the bare invite work without a website. The optional web link
is `https://join.example.org/join/#hf1-…`. Both join paths with and without
the final slash and older single `?invite=` links are accepted. Send new web
invites in the fragment to keep the code out of HTTP requests. Treat the
entire link as private. The app checks the mailbox before redemption, and
the mailbox checks validity, expiration and prior use.

## Choose services

Supply all four fields. Use HTTPS origins without a trailing slash, username,
query or fragment. Only the model URL can include a folder.

| Field | Riveras example | Effect |
|---|---|---|
| `mailbox` | `"https://mailbox.example.org"` | Required for creation, joining, sync, watch and recovery. Use the same origin across devices and upgrades. |
| `relay` | `null` | Direct nearby pairing. To allow fallback, use an explicit [iroh relay](../services/relay/) such as `"https://relay.example.org"`. Both ends must name the same route. |
| `models` | `null` | Disables catalog downloads. To use a mirror, set `"https://models.example.org/files"` and serve the exact catalog filenames and bytes there without redirects. |
| `wake` | `null` | Disables registration. Foreground sync still works. For iPhone and iPad use e.g. `{"origin":"https://wake.example.org","environment":"development"}`. |

The patch removes direct download URLs from the [Ask catalog](../assets/lists/models.json)
and maps the [voice catalog](../assets/lists/voice_models.json) to the same
folder when enabled. Lengths, hashes and notices stay unchanged. Supply only
files you may redistribute. Leave optional local voice support off without a
mirror. An Ask server the household explicitly chooses remains separate.

An optional [hub tunnel](home-node.md#away-from-home) advertises its own
route. Keep it off, or set the node’s `[tunnel]` `relay_urls` to `["none"]`
or your explicit relay. An empty list selects the configured Homefellow relay. When joining
a node nearby, pass the matching `--relay none` or relay URL. The app profile
does not rewrite a hub address, intercept network redirects or configure
other optional integrations.

For optional Apple push, the [wake relay](../services/wake/) needs its own
APNs setup with the app bundle ID allowed as a topic. Allow that relay on
the mailbox. Match the signing profile’s `development` or `production` push
environment and allow sandbox tokens for development. Mac and Android
registration stay off in these builds.

## Build from the patched checkout

Leave `HF_CHANNEL` unset. Use the platform tools directly. The standard
channel, signing and distribution wrappers are for the unmodified tree.

- **Android** — Follow the [SDK and NDK prerequisites](../apps/android/README.md).
  Run `(cd apps/android && ./gradlew :app:assembleRelease)` with a fresh
  native build. Only Release is enabled. It ignores official keystore settings
  and emits an unsigned APK. Use your own signing process. Verify the installed
  application ID, certificate fingerprint, scheme and exact HTTPS filters.
  The Kotlin namespace stays unchanged.
- **Apple** — On a Mac with [the build prerequisites](../apps/ios/README.md),
  run `sh apps/ios/scripts/build-ffi.sh aarch64-apple-ios` or
  `sh apps/macos/scripts/build-ffi.sh`, then `xcodegen generate` in the matching
  app directory. Open the generated project. Use your own matching manual
  signing profiles and build the Homefellow scheme in Release. Verify the
  signed app ID, Associated Domains entitlement and URL scheme. iOS also
  needs its `.ShareExtension` target, shared `group.<bundle>` app group,
  shared Keychain access group, `iCloud.<bundle>` Documents container and
  push entitlement when enabled. Mac omits Sparkle and its feed entirely.
  Plan to distribute updates yourself.

## Verify a build

The offline test applies a patch to copied source files. It cannot verify
OS domain associations or prove runtime connectivity. Rehearse with invented
data on signed Apple and Android devices. Block official destinations and
record only destination hosts. Start a home, join by code with the site
unavailable, sync an offline edit, retry, restart and recover from a backup.
Repeat with the HTTPS link, including app absent, cancellation and returning
after installation. Check that the fragment survives, a second use fails,
and a different host, scheme or mailbox cannot enroll. Test nearby pairing,
the optional mirror and push separately. Verify that Mac offers no updater.
