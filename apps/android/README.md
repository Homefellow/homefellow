# Homefellow for Android (`apps/android/`)

For your own identifiers, links and services use the [independent build guide](../../docs/independent-builds.md).

Kotlin + Jetpack Compose app for Android phones, tablets, and shared Family Screens, powered by the shared Rust
core (`crates/core`, `crates/commands`, `crates/near`, `crates/ffi`) via UniFFI Kotlin bindings.

## Requirements

- **JDK 17** and **Android SDK** with `ANDROID_HOME` set. Install SDK Platform 37.2
  to compile the app. It targets API 36 and supports API 23 and up.
- For Dev builds, install Android SDK Build-Tools with `aapt2`, `zipalign` and `apksigner`.
- For rebuilding the native Rust libraries (`libhomefellow_ffi.so`): Rust (`rust-toolchain.toml`), `cargo-ndk`,
  Android NDK (`ANDROID_NDK_VERSION`, default `29.0.14206865`), and targets `aarch64-linux-android`,
  `armv7-linux-androideabi`, `x86_64-linux-android`.

## Building & Testing

From the repository root, `scripts/test.sh android` runs the JVM suite on a
fresh checkout. It generates Kotlin bindings from the host Rust library with
file keys disabled. The same step runs in `scripts/test.sh full` when the
Android SDK and Java are present. Packaging an APK still needs the Android
native libraries.

The `runtimeAssets` Gradle task copies the five runtime catalogs, illustrations,
paintings, fonts and their notices from the shared assets. It excludes authoring
scripts and inputs already compiled into the app. The installed and release
checks compare the APK assets to the original bytes with
`python3 -IB apps/android/scripts/verify-assets.py "$APK"`.

```sh
# 1. Pure JVM unit tests (runs without rebuilding native .so libs when UniFFI bindings exist)
(cd apps/android && ./gradlew :app:testDebugUnitTest)

# 2. Build Debug and Release APKs (rebuilds Rust core automatically unless -PskipCore is passed)
(cd apps/android && ./gradlew assembleDebug assembleRelease)
(cd apps/android && ./gradlew -PskipCore assembleDebug assembleRelease)   # reuse prebuilt jniLibs/ and uniffi/

# 3. Rebuild the Rust core & UniFFI Kotlin bindings directly
apps/android/scripts/build-core.sh                   # all ABIs (arm64-v8a, armeabi-v7a, x86_64)
HOMEFELLOW_ANDROID_ABIS=x86_64 apps/android/scripts/build-core.sh  # fast emulator-only build

# 4. Instrumented tests on an emulator/device with a local mailbox
apps/android/scripts/test-device.sh

# On a disposable emulator, also open the app's own store on the main thread
apps/android/scripts/test-device.sh -Pandroid.testInstrumentationRunnerArguments.disposable=true
```

The disposable run also exercises Android’s document picker, alarm service
and notification permissions. Use a fresh English-language image with no
personal accounts. The backup test creates an empty Riveras directory in
Documents, checks the selected folder and releases the grant. On the API 23
build floor, the picker starts in Recent and the four calendar-provider tests
that need `ContentResolver.wrap` (API 29) do not run. This is supplemental
coverage. The supported range starts at API 30. Both API 36 profiles still
require the entire installed suite.

### Side-by-side builds

Set `HF_CHANNEL` for a device that also has a stable copy. Each channel has its
own Android package, private files, Keystore namespace, provider authorities,
launcher color and invitation links.

| HF_CHANNEL | Task | Name | Application ID | Invite scheme |
|---|---|---|---|---|
| development | assembleDebug | Homefellow Dev | org.homefellow.app.dev | homefellow-dev |
| staging | assembleRelease | Homefellow Nightly | org.homefellow.app.staging | homefellow-staging |
| production | assembleRelease | Homefellow | org.homefellow.app | homefellow |

Without `HF_CHANNEL`, CI and the disposable-device scripts retain both variants
under the **production ID**. Keep those scripts off personal devices. Default
Debug allows HTTP and starts with an empty mailbox. Supply `HF_MAILBOX_ADDRESS`
through the environment or `-P` to use a local mailbox. Production Release uses
`https://mailbox.homefellow.org` for setup and recovery. It also accepts
self-hosted HTTPS invitations and claims the verified public HTTPS join links.

Dev and Nightly only enroll at their configured mailbox, including pasted and
scanned invitations, recovery with or without a backup, and debug commands.
Use fictional data and dedicated test origins without a trailing slash. Dev
allows a local HTTP mailbox and disables enrollment when the address is empty.
Side-by-side enrollment requires an HTTPS mailbox in both test apps. They use
direct iroh only, with no public relay fallback. Nightly requires separate
HTTPS mailbox and wake origins. The wake setting records the intended service.
Android uses the live mailbox watch and background sync and does not register
for push. All three can read public model weights or use `HF_MODEL_BASE_URL`.

From `apps/android`, after `scripts/build-core.sh` for the required ABIs, run
the build and verifier with the same environment. These examples make
unsigned Release APKs when signing variables are unset.

```sh
(
    export HF_CHANNEL=development
    ./gradlew :app:assembleDebug -PskipCore
    scripts/verify-apk.sh --channel development --signed app/build/outputs/apk/debug/app-debug.apk
)
(
    export HF_CHANNEL=staging
    export HF_MAILBOX_ADDRESS="${TEST_MAILBOX:?}" HF_WAKE_RELAY="${TEST_WAKE:?}"
    ./gradlew :app:assembleRelease -PskipCore
    scripts/verify-apk.sh --channel staging app/build/outputs/apk/release/app-release-unsigned.apk
)
(
    export HF_CHANNEL=production
    ./gradlew :app:assembleRelease -PskipCore
    scripts/verify-apk.sh --channel production app/build/outputs/apk/release/app-release-unsigned.apk
)
```

Both Release builds use R8, resource shrinking, HTTPS and ARM only. Copy the
verified APK aside **before switching channels** because Gradle reuses the
Release output directory. Use `--version-name` and `--version-code` to check
overrides. The verifier defaults to production even when `HF_CHANNEL` is set.

Nightly signing uses `HF_ANDROID_STAGING_KEYSTORE`,
`HF_ANDROID_STAGING_KEYSTORE_PASSWORD`, `HF_ANDROID_STAGING_KEY_ALIAS` and
optionally `HF_ANDROID_STAGING_KEY_PASSWORD` (defaults to the store password).
Use a dedicated, stable test key. Nightly ignores production signing settings.
For a signed Release APK, check `app-release.apk` with `--signed`.
`release-app.sh` and `HF_ANDROID_KEYSTORE` remain production-only.

## Architecture Notes

Maintenance editors use `HomeModel.maintenance` in `home/MaintenanceActions.kt`.
The command encoder in `core/MaintenanceCalls.kt` accepts a reviewed record for
a correction or removal, and returns a typed `SavedRow` through the ordinary
save lifecycle. `home/MaintenanceJson.kt` reads history and supply choices.
`MaintenanceContractTest` uses the shared Riveras cases from
`crates/ffi/tests/fixtures`. Only JVM and instrumentation tests package the examples.

- **Per-ABI Ask features:** 64-bit ABIs (`arm64-v8a`, `x86_64`) compile with `ask-local` (on-device `llama.cpp` +
  `libc++_shared.so`). The 32-bit `armeabi-v7a` build uses `ask-agent` (remote or home model over HTTP/HTTPS).
  For real inference on x86_64, the backend checks for FMA, AVX2, F16C, BMI2 and SSE4.2.
  Check the guest flags with `adb shell cat /proc/cpuinfo`. A default emulator can mask
  these even on a compatible host. On a Linux KVM host that supports all five,
  append `-qemu -cpu host` to the emulator arguments for this test. Keep the
  ordinary emulator run for the installed suite. Record the model, guest memory
  and CPU flags separately from physical Android results.
- **Key storage:** Keys are sealed with AES-256-GCM under a non-exportable Android Keystore key inside the app's
  no-backup directory.
- **QR & Pairing:** Uses CameraX + ZXing (zero Google Play Services dependency) and `crates/near` (`hfnear2:` over
  iroh).

## Helper Scripts (`apps/android/scripts/`)

| Script | Purpose |
|---|---|
| `build-core.sh` | Cross-compile `crates/ffi` with `cargo-ndk`, strip `.so` files, generate Kotlin UniFFI bindings |
| `test-device.sh` | Start temporary mailboxes for admissions and editors and a loopback Ask card fixture for the emulator, then run `:app:connectedDebugAndroidTest` |
| `cmd.sh` | Send a single JSON core command to a debug build via `adb` broadcast |
| `screen-shots.sh` | Seed the Riveras via `homefellow-cli`, join an emulator as a shared Family Screen, capture screenshots |
| `interop.sh` | Cross-platform iOS ↔ Android sync test (requires `HOMEFELLOW_IOS_HOST` and `HOMEFELLOW_MAILBOX`) |
| `near-interop.sh` | Cross-platform iOS ↔ Android reverse-joining test over iroh (requires `HOMEFELLOW_IOS_HOST`) |

Both interop scripts reinstall the app and erase its data on the selected
devices. Use a disposable emulator selected by `ANDROID_SERIAL`, a dedicated
`HOMEFELLOW_APP_SIM` and a separate `HOMEFELLOW_IOS_DIR` containing the
debug simulator build. Build the debug APK locally. Use only a test mailbox.
`interop.sh both` checks joining in both directions with personal devices.
`near-interop.sh` starts a temporary mailbox and checks admission as a
shared Family Screen. To use an existing disposable mailbox forwarded
to the same loopback port on both test devices, set `HOMEFELLOW_MAILBOX`
to its local HTTP URL and run `near-interop.sh --loopback-mailbox`.
In that mode, set `HOMEFELLOW_TEST_RELAY` to a separate forwarded
loopback HTTP relay URL to keep iroh traffic on the test network.
Otherwise the app uses its usual relay fallback.
