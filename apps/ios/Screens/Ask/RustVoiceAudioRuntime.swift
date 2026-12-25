import Foundation

// Concrete adapter connecting `VoiceAudioRuntime` to the UniFFI-generated `VoiceEngine`
// (`crates/ffi/src/voice_runtime.rs`), shared directly by iOS, iPadOS, and macOS.

/// Live on-device voice runtime backed by Rust `VoiceEngine` (`sherpa-onnx` when `voice-local` is built).
final class RustVoiceAudioRuntime: VoiceAudioRuntime, @unchecked Sendable {
    /// The linked core decides whether this build can use downloaded voice models.
    static let available = VoiceEngine(numThreads: 1).status().available

    private let engine: VoiceEngine

    init(numThreads: UInt32 = 2) {
        self.engine = VoiceEngine(numThreads: numThreads)
    }

    func status() -> VoiceEngineState {
        let s = engine.status()
        return VoiceEngineState(
            available: s.available,
            vadLoaded: s.vadLoaded,
            kwsLoaded: s.kwsLoaded,
            sttLoaded: s.sttLoaded,
            ttsLoaded: s.ttsLoaded
        )
    }

    func loadVad(modelPath: String) throws {
        try engine.loadVad(modelPath: modelPath)
    }

    func loadKws(modelDir: String, phrase: String) throws {
        try engine.loadKws(modelDir: modelDir, phrase: phrase)
    }

    func loadStt(modelDir: String) throws {
        try engine.loadStt(modelDir: modelDir)
    }

    func loadTts(modelDir: String) throws {
        try engine.loadTts(modelDir: modelDir)
    }

    func processVad(pcm16k: [Float]) throws -> VoiceVadState {
        switch try engine.processVad(pcm16k: pcm16k) {
        case .silence: return .silence
        case .speech: return .speech
        case .endOfSpeech: return .endOfSpeech
        }
    }

    func processWakeWord(pcm16k: [Float]) throws -> String? {
        try engine.processWakeWord(pcm16k: pcm16k)
    }

    func transcribe(pcm16k: [Float]) throws -> String {
        try engine.transcribePcm(pcm16k: pcm16k)
    }

    func synthesizeStream(
        text: String,
        voiceId: String,
        speed: Float,
        generation: UInt64,
        onChunk: @escaping @Sendable ([Float], UInt32, UInt64) -> Bool
    ) throws {
        let sink = ClosurePcmSink(onChunk)
        try engine.synthesizeStream(
            text: text,
            voiceId: voiceId,
            speed: speed,
            generation: generation,
            sink: sink
        )
    }

    func cancelTts() { engine.cancelTts() }
    func unloadStt() { engine.unloadStt() }
    func unloadTts() { engine.unloadTts() }
    func releaseAll() { engine.releaseAll() }
}

private final class ClosurePcmSink: VoicePcmSink, Sendable {
    private let handler: @Sendable ([Float], UInt32, UInt64) -> Bool

    init(_ handler: @escaping @Sendable ([Float], UInt32, UInt64) -> Bool) {
        self.handler = handler
    }

    func onChunk(samples: [Float], sampleRateHz: UInt32, generation: UInt64) -> Bool {
        handler(samples, sampleRateHz, generation)
    }
}
