# Homefellow on iPhone and iPad

For your own identifiers, links and services use the [independent build guide](../../docs/independent-builds.md).

Use a Mac with Xcode, XcodeGen and Rust via rustup. The simulator build
targets Apple silicon. From the repository root, with the default channel
and a disposable simulator, build the app locally.

```sh
rustup target add aarch64-apple-ios-sim
apps/ios/build.sh --debug-only
```

The [build script](build.sh) generates the UniFFI bindings, framework,
asset catalog and Xcode project. The Debug simulator product is
`apps/ios/build/Build/Products/Debug-iphonesimulator/Homefellow.app`.
The default simulator build uses the app’s regular bundle ID. For a
separate identity, use the [Apple development build](../apple/README.md).
The [project definition](project.yml) is the source for project changes.

## Add a screen

1. Start with the relevant [app flow](../../docs/app.md) and a fictional
   example in [the preview fixtures](Core/Preview/). Check the current
   navigation and [routes](App/Routes.swift). Keep activation and access
   checks in the existing session.
2. Put the view and its interactions in [Screens](Screens/). Use system
   controls, [design components](Design/) and the current width and text
   size. Check keyboard navigation, VoiceOver, larger text and both
   orientations. Keep a sheet’s unsaved edits when another device syncs.
3. Use [HomeStore](Core/HomeStore.swift) and [typed calls](Core/CoreCalls.swift).
   The Mac shares this layer. For a new command follow
   [the appliance example](../../CONTRIBUTING.md#change-an-appliance-reminder).
   Exercise permission changes and refused or interrupted saves.
4. For a [Family Screen](Screens/Screen/), use the restricted view of the
   household. Check that a shared screen cannot reveal personal Ask
   history or private lists after a role change or a resume.
5. Update the area’s places, [unit tests](Tests/) and [UI tests](UITests/).
   Check the [browser inventory](../web/COVERAGE.md) if the set of
   example screens changes.

## Inspect the result

The [harness](../../tools/harness/README.md) supports a separate build Mac
and simulated households. Use a dedicated simulator and build directory
for each run. The [client guide](../../docs/clients.md#installed-checks)
distinguishes simulator checks, shared Apple tests and installed builds.
The local Debug build alone does not exercise the Release checks.

### Reuse an installed preview between UI tests

On a disposable Debug simulator, set `TEST_RUNNER_HF_GROCERY_SESSION=1`
for the iPhone grocery journeys or `TEST_RUNNER_HF_HOUSEHOLD_SESSION=1`
for compatible Household journeys. These are test runner settings. Omit
both for a separate launch per test. Run the same selectors in both modes
when changing the fixtures or the reset logic.

Each eligible test still drives the installed app. The first one launches
it. Later tests request a fresh in-memory household, store, router and
view hierarchy. The runner waits for the new route and generation to
mount. A missing reply or unexpected exit fails the test. A failed test
or an incompatible launch ends the session.

Keep real launches for startup, persistence, links, authentication,
accessibility settings and rotation. Run new routes separately until
their fixtures have been checked in isolation and in a different order.

## A build for real phones

Physical devices need a suitable signing identity and provisioning
profile. The release scripts use the production app identity. Both commands
sign the build. Only `release` also publishes it. Check that
[authorization](../../AGENTS.md#scope-of-authorization) covers the intended actions and destination. See
[release checks](../../docs/releases.md) and [qualification](../../docs/qualification.md).

Use only a dedicated test device with fictional accounts and calendars.
Check real camera pairing, Keychain behavior, calendar access, reminders
and the share extension on the device. Verify push only with matching
entitlements, configuration and test infrastructure. Record unavailable
checks explicitly.
