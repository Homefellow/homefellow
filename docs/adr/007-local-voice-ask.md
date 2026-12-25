# ADR 007: Local Bidirectional Voice for Ask (Streaming Cascade)

**Accepted for the separation of voice and household actions.** Runtime
availability depends on the build, platform and installed models.

## Decision

The [voice crate](../../crates/voice/src/lib.rs) separates listening,
recognition, the Ask turn and speech output. This lets the app cancel
speech without losing a chat, use different models on smaller devices
and keep the same permission checks for spoken and typed questions.

A transcript enters the ordinary [Ask session](../architecture.md#ask).
The presentation layer can omit formatting and split speech into sentences.
It does not change the meaning of the answer. The [voice API](../ffi.md#voice-ask)
keeps settings on the device. Wake-word support requires an available runtime
and configuration. The catalog alone does not enable the microphone.

The [catalog](../../assets/lists/voice_models.json) pins optional downloads.
The direct audio runtime requires `voice-local`. Check runtime status before
offering it. The [browser speech preview](../../apps/web/README.md#optional-speech)
has its own setup.

## Alternatives and consequences

A single speech-to-speech model would couple recognition, tool selection
and output to one model and memory budget. Separate stages let the existing
agent keep its tool history and allow speech components to unload between
uses. They also need coordination when a person interrupts playback.
Voice selection affects runtime dependencies, model attribution and the
size of a download. Review those inputs for each package.

See the [voice catalog tests](../../crates/voice/src/catalog.rs),
[turn state machine](../../crates/voice/src/engine.rs) and
[native integration](../clients.md#native-voice-turns).
