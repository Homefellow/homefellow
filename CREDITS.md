# Credits and notices

## Homefellow

Homefellow began as a project by [@johncantrell97](https://github.com/johncantrell97).
Development included assistance from Claude Opus 5.5, Claude Fable 5.2
and Claude Sonnet 5.5. All original material in this repository is available,
to the extent Homefellow holds the rights, under your choice of the
[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE) license. This includes
software, documentation, examples, original data and artwork.

## Artwork

The folded crane, profile illustrations, paintings and fictional Rivera
scenes were created for Homefellow. The collection includes generated
artwork. The [Rivera album](apps/web/RIVERA-PHOTOS.md) describes how
the example photos were made. See the [asset inventory](docs/distribution.md#source-and-media)
for the artwork and the separate font notices.

The same license choice applies to the original artwork, including the
crane and icons, the Rivera album and onboarding images, and illustrations
drawn in code, such as the vehicles. Follow the notice requirements of the
license you choose.

Homefellow reserves its name, logos and other brand identifiers as marks.
The copyright licenses grant no trademark rights. You can credit
Homefellow and describe your project's origin. Do not present a modified
build or independent service as official or imply affiliation, sponsorship
or endorsement by Homefellow.

## Sources and notices

| Material | Source and notices |
| --- | --- |
| Local inference | [Goose, oi-kit-local-inference](vendor/oi-kit-local-inference/HOMEFELLOW.md) records the upstream revision, package digest and Homefellow modifications. The [manifest](vendor/oi-kit-local-inference/Cargo.toml) specifies Apache 2.0. |
| Android build tools | The [Gradle launcher](apps/android/gradlew) carries an Apache-2.0 header. The [wrapper JAR](apps/android/gradle/wrapper/gradle-wrapper.jar) includes `META-INF/LICENSE` and identifies Apache-2.0 in its manifest. |
| Code of conduct | [Contributor Covenant 2.1, CC BY 4.0, adapted for Homefellow](CODE_OF_CONDUCT.md#attribution) |
| App fonts | [Onest](assets/fonts/OFL-onest.txt) and [Gloock](assets/fonts/OFL-gloock.txt), both under the SIL Open Font License 1.1 |
| Browser speech | [Flite](apps/web/licenses/flite.txt) and [ONNX Runtime Web](apps/web/licenses/onnxruntime-web.txt) |
| Browser inference | [oi-kit-agent and oi-kit-provider-types](apps/web/agent/Cargo.toml) from Goose (Apache 2.0), [Wllama and its compatibility package](apps/web/package-lock.json) (MIT) |
| Browser scanning | [ZXing WASM and Tesseract.js Core](apps/web/ui/licences.tsx). The [English package notice](apps/web/licenses/english-package.txt) identifies the source of the trained data and covers the npm package only. |
| Household catalogs | [List sources and vehicle data](assets/lists/README.md) |
| Demo artwork | [Rivera album](apps/web/RIVERA-PHOTOS.md) and [onboarding illustrations](apps/web/ui/riveras/) |

The upstream inference README refers to a sibling package,
`oi-kit-providers`, in the [Goose workspace](https://github.com/aaif-goose/goose).
Homefellow vendors the local inference crate alone. See the
[patch notes](vendor/oi-kit-local-inference/HOMEFELLOW.md) for the
source revision and the files changed here.

Third-party code, fonts, data and marks keep their own terms. The project
licenses do not grant rights in third-party model outputs, downloaded
weights or voice files. See the [distribution inventory](docs/distribution.md)
for dependencies, build inputs, sample data and package reviews.
The [Ask](assets/lists/models.json) and [voice](assets/lists/voice_models.json)
catalogs record notices and digests for separate downloads. The browser uses
separate model manifests for [2B](apps/web/ui/ask/release.json) and
[0.8B](apps/web/ui/ask/compact.json). Its [optional speech build](apps/web/README.md#optional-speech)
repackages parts of two voice downloads.
