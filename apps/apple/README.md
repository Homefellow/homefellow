# Apple development and Nightly builds

Run these from the repository root on a Mac with Xcode, XcodeGen, Python 3.9+
and the same Rust targets as the platform builds. Use a dedicated build copy.
Build one channel at a time per platform because the Rust framework, generated
assets and disposable Xcode project are regenerated in that copy.

| HF_CHANNEL | App | Bundle ID | Invite scheme | Configuration |
|---|---|---|---|---|
| development | Homefellow Dev | org.homefellow.app.dev | homefellow-dev | Debug |
| staging | Homefellow Nightly | org.homefellow.app.staging | homefellow-staging | Release |
| production or unset | Homefellow | org.homefellow.app | homefellow | Existing platform scripts |

For a disposable build set `HF_MAILBOX_ADDRESS` to a test origin. Local HTTP
is supported in Debug. Leaving it empty disables enrollment in Dev. For
Nightly export the exact HTTPS origin from the mailbox staging Worker config.
The wake origin, if supplied, must match the wake staging Worker. The build
checks these against `services/{mailbox,wake}/wrangler.staging.toml`.
Use only invented households and calendars. Contacts, Photos and EventKit
access still see the system accounts you grant.

```sh
HF_CHANNEL=development apps/apple/build.sh ios
HF_CHANNEL=development apps/apple/build.sh macos

# With the staging environment exported
HF_CHANNEL=staging apps/apple/build.sh ios
HF_CHANNEL=staging apps/apple/build.sh macos
```

The iOS command targets the simulator. The per-platform `apps/ios/build.sh`
and `apps/macos/build.sh` dispatch to these same builds when given either
preview channel. Without a channel those scripts retain the production ID
even in Debug. Use a dedicated simulator or Mac account for those tests.

Nightly outputs land under these paths.

- `apps/ios/build/staging/Build/Products/Release-iphonesimulator/Homefellow Nightly.app`
- `apps/macos/build/staging/Build/Products/Release/Homefellow Nightly.app`

Dev uses `development`, `Debug` and `Homefellow Dev.app` in the corresponding
paths. Both generate `HomefellowPreview.xcodeproj` from the platform's
resolved XcodeGen project, exclude local xcconfig overrides and badge only
generated icon copies. `HF_DEVICE_BUILD_NUMBER` overrides the default UTC
minute. `HF_MODEL_BASE_URL` may override the read-only public model folder
or be empty. Nothing here installs, uploads or publishes a package.

## Signing and capabilities

Simulator and Mac builds use local ad hoc signatures by default. For a
signed Mac app, set `HF_MAC_SIGN_IDENTITY` to an existing local identity.
There is no Mac updater, feed, notarization or DMG in either preview.

For a physical iPhone or iPad, set `HF_IOS_PROFILE` to the file for an
already installed development or Ad Hoc profile with the exact preview
bundle ID, and use the matching certificate in the local Keychain.

```sh
HF_CHANNEL=staging apps/apple/build.sh iphone
```

The resulting `.app` uses `Release-iphoneos` in the Nightly path. Manual
signing uses the profile's team and UUID. No provisioning updates or
device registration are requested. When `HF_WAKE_RELAY` is supplied the
profile must allow push. The signature and registration use the profile's
APNs environment and the preview bundle ID. Omit the variable to build
without push. Mac and simulator previews always omit wake registration.
A working relay, provider key, correct topic and physical delivery still
need independent qualification.

Previews omit Share, app groups, associated domains and iCloud Documents.
Automatic cloud backups are unavailable. Manual backup still works after
enrollment. Application Support, Keychain services, background tasks, local
notifications, model transfers and calendar links use the installed identity.
Use a same-channel invite link or scan its QR. Start, invite and recovery
requests must match the configured test mailbox. Side-by-side transfer is
disabled because its sealed invitation cannot be checked here before
enrollment. Production still accepts self-hosted mailboxes and web links.
The production distribution scripts refuse preview channels and staging
services.

The older `tools/harness/device.py` path retains its separate Release, .dev
identity and existing automatic signing workflow. It can use an explicitly
selected staging mailbox. Its Mac zip contains `Homefellow Dev.app`. It
shares storage with Dev. Earlier device builds claimed a different Keychain
group, so use a disposable household and retain recovery material before
updating one. No migration reads the production Keychain group.

Run `python3 -IB -m unittest discover -s apps/apple -p 'test_*.py'` for
selection, metadata and mock profile checks, and `swift test --package-path
apps/apple` for mailbox, invite and calendar link boundaries. Each preview
build also checks the resulting bundle and signature.

## Fast checks on Linux

With Docker installed, run these commands from the repository root.

```sh
docker pull swift:6.2-noble  # One-time setup if the image is missing
scripts/test-apple-linux.sh
```

The script uses the local image offline as your user with read-only sources,
up to four CPUs and 6 GiB of memory. SwiftPM reuses build products under
`tools/harness/out/apple-linux/` and runs the tests on every invocation.

It first parses iOS Swift sources for syntax errors using the simulator target.
This step cannot type-check Apple framework calls. It then runs the shared
Swift package, the app's date, birthday wheel, debounce
and Ask model catalog XCTest cases, and the offline client exchange checks
from `NativeWireTests.swift`. Linux reads the catalog from the source tree.
Keep running Xcode checks for app packaging, Apple frameworks, the full
native test suites and simulator behavior.
