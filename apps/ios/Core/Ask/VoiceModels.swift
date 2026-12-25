import Foundation

// Typed models for Ask's local bidirectional voice pipeline (crates/ffi/src/voice.rs and
// assets/lists/voice_models.json). Pure Foundation so apps/ios and apps/macos share them directly.

/// Role an on-device voice model plays in the local Ask cascade.
enum VoiceRole: String, Codable, Hashable, Sendable, CaseIterable {
    case vad, kws, stt, tts
}

/// One curated preset voice offered by a local TTS model (such as Kyutai Pocket TTS).
struct VoicePreset: Codable, Hashable, Identifiable, Sendable {
    let id: String
    let name: String
    let line: String
}

/// One downloadable on-device voice asset from `assets/lists/voice_models.json`.
struct VoiceModelEntry: Codable, Hashable, Identifiable, Sendable {
    let id: String
    let role: VoiceRole
    let name: String
    let file: String
    let bytes: Int64
    let sha256: String
    let sizeWords: String
    let line: String
    let notice: String
    let memoryNeeded: UInt64
    let languages: [String]
    let recommended: Bool
    let platforms: [String]?
    let url: String?
    let voices: [VoicePreset]?

    /// Whether this entry targets the running Apple platform (`ios` or `macos`).
    var supportsCurrentPlatform: Bool {
        guard let platforms else { return true }
        #if os(macOS)
        return platforms.contains("macos")
        #else
        return platforms.contains("ios")
        #endif
    }

    /// Loads `assets/lists/voice_models.json` from the app bundle; empty if missing.
    static var bundled: [VoiceModelEntry] {
        struct Document: Decodable { let models: [VoiceModelEntry] }
        guard let url = Bundle.main.url(forResource: "voice_models", withExtension: "json"),
              let data = try? Data(contentsOf: url),
              let doc = try? CoreJSON.decoder.decode(Document.self, from: data)
        else { return [] }
        return doc.models
    }
}

/// Where TTS synthesis runs for a device's hardware tier (`TtsStrategy` in `crates/voice`).
enum VoiceTtsStrategy: String, Codable, Hashable, Sendable {
    case onDevice = "on_device"
    case homeNode = "home_node"
    case systemTts = "system_tts"
}

/// Recommended local voice pack computed by Rust for this device's platform and RAM.
struct VoicePlan: Codable, Hashable, Sendable {
    let vadId: String?
    let kwsId: String?
    let sttId: String?
    let ttsId: String?
    let ttsStrategy: VoiceTtsStrategy
    let sequentialUnload: Bool
    let totalDownloadBytes: Int64
}

/// Reply of `voice_catalog`.
struct VoiceCatalogReply: Codable, Hashable, Sendable {
    let models: [VoiceModelEntry]
    let voices: [VoicePreset]
    let plan: VoicePlan?
}

/// When Ask reads answers aloud on this device (`ReadAloud` in `crates/voice`).
enum VoiceReadAloud: String, Codable, Hashable, Sendable, CaseIterable {
    case off
    case voiceTurns = "voice_turns"
    case always
}

/// Device-local voice settings for Ask (`ask.voice`, never synced across devices).
struct VoiceSettings: Codable, Hashable, Sendable {
    var readAloud: VoiceReadAloud
    var voiceId: String
    var speechRate: Double
    var wakeWordEnabled: Bool
    var wakePhrase: String
    var autoSendOnPause: Bool
    var followUpWindowSecs: Int
    var sttModelId: String?
    var ttsModelId: String?

    static let defaults = VoiceSettings(
        readAloud: .voiceTurns,
        voiceId: "alba",
        speechRate: 1.0,
        wakeWordEnabled: false,
        wakePhrase: "Hey Homefellow",
        autoSendOnPause: true,
        followUpWindowSecs: 5,
        sttModelId: nil,
        ttsModelId: nil
    )
}

/// Reply of `voice_prepare_spoken`.
struct VoiceSpokenReply: Codable, Hashable, Sendable {
    let cleaned: String
    let chunks: [String]
}

/// Speech-activity decision emitted for a 16 kHz mono PCM frame (mirrors UniFFI `VoiceVadDecision`).
enum VoiceVadState: String, Codable, Hashable, Sendable {
    case silence, speech, endOfSpeech = "end_of_speech"
}

/// Snapshot of which on-device voice models are resident in memory (mirrors UniFFI `VoiceRuntimeStatus`).
struct VoiceEngineState: Equatable, Sendable {
    let available: Bool
    let vadLoaded: Bool
    let kwsLoaded: Bool
    let sttLoaded: Bool
    let ttsLoaded: Bool
}

/// Platform-agnostic interface matching the UniFFI `VoiceEngine` object (`crates/ffi/src/voice_runtime.rs`),
/// letting Ask's voice coordinator and unit tests run against either the local `sherpa-onnx` engine or a script.
protocol VoiceAudioRuntime: AnyObject, Sendable {
    func status() -> VoiceEngineState
    func loadVad(modelPath: String) throws
    func loadKws(modelDir: String, phrase: String) throws
    func loadStt(modelDir: String) throws
    func loadTts(modelDir: String) throws
    func processVad(pcm16k: [Float]) throws -> VoiceVadState
    func processWakeWord(pcm16k: [Float]) throws -> String?
    func transcribe(pcm16k: [Float]) throws -> String
    func synthesizeStream(
        text: String,
        voiceId: String,
        speed: Float,
        generation: UInt64,
        onChunk: @escaping @Sendable ([Float], UInt32, UInt64) -> Bool
    ) throws
    func cancelTts()
    func unloadStt()
    func unloadTts()
    func releaseAll()
}
