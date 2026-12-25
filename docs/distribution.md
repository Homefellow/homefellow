# Distribution inputs

All original Homefellow material, including code, documentation, examples
and artwork, is available under [MIT](../LICENSE-MIT) or
[Apache-2.0](../LICENSE-APACHE), at your choice. Other inputs have their own
sources and terms. A build may include additional dependencies and downloads.
Review each package against its actual contents and keep the applicable
notices. Check rights for any material with an uncertain source before
redistributing it.

## Source and media

The project owner confirms that the crane, avatars, paintings and fictional
Rivera artwork were created for Homefellow, including generated images.
See [artwork and brand use](../CREDITS.md#artwork) for the scope of the
project’s permissions and the distinction between artwork and marks.

| Material | Current evidence | Before distribution |
| --- | --- | --- |
| [Brand](../assets/brand) | Five SVG masters and eight rendered icons and launch images. See the [renderer](../scripts/build-brand-icons.py), the [Android drawables](../apps/android/app/src/main/res/drawable) and the crane drawn in [Swift](../apps/ios/Design/CraneMark.swift) and [Kotlin](../apps/android/app/src/main/java/org/homefellow/app/design/CraneMark.kt). | Distinguish reuse of artwork from presenting a build as official. Check store-specific materials separately. |
| [Illustrations](../assets/faces) and [paintings](../assets/paintings) | The face directory has 88 JPEGs and the tray catalog. The six paintings are shared client art. | Preserve notices under the chosen license. |
| Vehicle illustrations | [Swift](../apps/ios/Design/VehicleArt.swift), [Kotlin](../apps/android/app/src/main/java/org/homefellow/app/home/VehicleArt.kt) and [browser](../apps/web/ui/vehicles.tsx) source files contain the drawing paths. | Apply the same license choice to original drawings in code. |
| [Fonts](../assets/fonts) | Four Onest 2.001 weights and Gloock Regular 1.000. The embedded copyrights match the [Onest](../assets/fonts/OFL-onest.txt) and [Gloock](../assets/fonts/OFL-gloock.txt) notices. | Preserve each notice and verify the actual files in the built packages. |
| Browser samples | [Album record](../apps/web/RIVERA-PHOTOS.md) for eleven generated fictional photos. The [sample library](../apps/web/ui/sampleLibrary.json) names the photos. The five [onboarding images](../apps/web/ui/riveras), [sample data](../apps/web/ui/riveras.ts) and four [Ask 2B text and tool replays](../apps/web/ui/ask/native-examples.json) are separate inputs. | Check the source of text replays separately from image credits. Keep local user uploads and unreleased scenes outside Git. |
| Lists | [List sources](../assets/lists/README.md) distinguish curated entries, generated tables and vehicle data from vPIC. | Preserve source references and review applicable data and brand terms. Android packages five runtime catalogs. Authoring tools stay out of the APK. |

## Runtime and development dependencies

- The [local inference patch record](../vendor/oi-kit-local-inference/HOMEFELLOW.md)
  lists the upstream archive digest, source revision and replacement
  tests. The [vendored copy](../vendor/oi-kit-local-inference) includes
  six modified source files and two new modules.
- The [workspace](../Cargo.toml) overrides netdev 0.46.3 with
  `b3bfb0fb5595cd143bfa0b9f07d1ad6e0ef0c313` for public iOS
  APIs. The [lockfile](../Cargo.lock) also lists netdev 0.45.1 from
  crates.io. Check the MIT notice against the pinned source. Remove the
  override only after testing a released replacement on simulator and
  device, including iroh pairing.
- The [browser builder](../apps/web/scripts/build.mjs) copies notices for
  the WASI shim, fflate, React, Lucide, wllama, hashing, model, ZXing,
  Tesseract and fonts. Bundled JavaScript also has linked legal comments.
  The [license screen](../apps/web/ui/licences.tsx) links both wllama
  engines to the main package’s license. Check the compatibility build
  and embedded native libraries separately.
- The browser builder writes both compressed and uncompressed copies
  of `4.0.0_best_int/eng.traineddata.gz` from `@tesseract.js-data/eng`
  1.0.0. The [MIT package notice](../apps/web/licenses/english-package.txt)
  leaves the trained data’s terms open. [Android](../apps/android/app/build.gradle.kts)
  bundles ML Kit text recognition. The [APK asset check](../apps/android/scripts/verify-assets.py)
  excludes the ML Kit OCR directory. [iOS](../apps/ios/Screens/Home/Add/VIN.swift)
  and [macOS](../apps/macos/Screens/MacAddSheet.swift) use Apple system
  frameworks for text scanning.
- [Ask models](../assets/lists/models.json) list six artifacts and
  their own notices. The browser has separate
  [main](../apps/web/ui/ask/release.json) and
  [compact](../apps/web/ui/ask/compact.json) pins. The six
  [voice entries](../assets/lists/voice_models.json) include MIT,
  Apache-2.0 and CC-BY-4.0 notices. Verify the exact upstream weights,
  derivatives, training sources, runtime, voice inputs and attribution
  for any distribution. A hash verifies bytes only.
- [Native Pocket TTS](../crates/voice/src/local.rs) looks for preset WAV
  files under `voices/` and `test_wavs/`, with `test_wavs/bria.wav` as a
  fallback. Check which recordings the archive contains and which are used.
  The [optional browser builder](../apps/web/scripts/prepare-voice.mjs)
  repackages Moonshine Tiny and Pocket TTS with ONNX Runtime Web. It
  derives prompts from Flite’s slt and rms voices. The
  [wake phrase patterns](../apps/web/scripts/voice-patterns.mjs) also
  use awb and kal16.
  The speech build includes archive licenses, ONNX third-party notices
  and the [browser notices](../apps/web/licenses) for Flite and ONNX Runtime Web.
- Inventory dependencies from each of the five Cargo locks, the browser npm
  lock and the Android build. The SHA-256 of the [tracked wrapper JAR](../apps/android/gradle/wrapper/gradle-wrapper.jar)
  and the [configured ZIP checksum](../apps/android/gradle/wrapper/gradle-wrapper.properties)
  match Gradle’s [9.8.2 release checksums](https://gradle.org/release-checksums/)
  for the wrapper and binary-only distribution, respectively.
  Include compiled code, bundled OCR, [Sparkle](../apps/macos/project.yml),
  system extensions and optional native runtimes.
  Check notices against the selected features and actual package.
  A dependency scan alone cannot approve a binary.
- The [benchmark](../bench/README.md) includes the public suite and two
  submission manifests for Ask 2B. The [browser](../bench/submissions/example.json)
  and [native](../bench/submissions/homefellow-ask-2b-v1-native.json) manifests
  pin different GGUF digests. The [training example](model-development.md) uses
  scripted data. Keep model outputs, held-out tasks, grading services,
  training data, checkpoints and credentials outside Git.

## Build paths

The [compiler wrapper](../scripts/build_paths.py) remaps local paths in Rust
and C/C++ diagnostics. Android checks the stripped Homefellow library. The
browser checks the WASI module before bundling it. The Home Node packager
checks both new and prebuilt binaries before creating an archive. The mailbox
and wake release builds check the Wasm and JavaScript entry point, including
when Wrangler rebuilds them. The simulator and macOS release checks also
inspect their main executables. A stale CMake cache can retain absolute
paths even after recompilation. In that case, set a fresh
`CARGO_TARGET_DIR` for the affected build. Keep the existing caches available
to their other users. Review the final export separately, including any
optional binaries. Shards share one browser bundle and verify its digest.
Independent builds can still differ.

## Compatibility and generated content

Keep regression inputs independent of generation. Four core SQLite stores
exercise [older lists](../crates/core/src/tests/lists_older.rs),
[devices](../crates/core/src/tests/devices_older.rs),
[calendar notes](../crates/core/src/tests/calendar_notes.rs) and
[the frozen household](../crates/core/src/tests/v1_baseline.rs).
The [protocol backup](../crates/protocol/tests/v1_kat.rs),
[mailbox database](../crates/mailbox/tests/migration.rs) and eight
[local Worker files](../services/mailbox/fixtures/README.md) exercise older
formats. Review fixture history and verify synthetic origin before public
export. Never replace them with device data. Keep these and the
[command examples](../crates/ffi/tests/fixtures) in the test suites.

[Command generation](../CONTRIBUTING.md#change-an-appliance-reminder)
covers policy, models, wire checks, request adapters, refusal codes and
the operation index. The [contract scripts](../scripts/contracts) also
verify limits, app choices, household rules, [tokens and list terms](../assets/design).
Run the named generator with `--write` for an intentional source change.
Do not edit
generated values by hand. Local builds create UniFFI bindings, compiled
libraries, Xcode projects, app bundles, screenshots and browser output
outside the tracked sources.

Use [the source review procedure](releases.md#reviewing-source-for-distribution)
and record the commit, selected history, package hashes and unresolved
materials privately. `cargo package --locked --offline --list --manifest-path <path>/Cargo.toml` lists a Rust source package. Compare it with the
distribution content and [APK verifier](../apps/android/scripts/verify-assets.py).
A Cargo package can include development tests that an app does not ship.
