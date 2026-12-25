import Foundation

// Typed FFI calls for Ask's local voice pipeline (crates/ffi/src/voice.rs). Pure Foundation so
// apps/ios and apps/macos share them directly. Every command runs on the core's read path.

extension Core {
    /// Current Apple platform tag matching `assets/lists/voice_models.json`.
    static var voicePlatform: String {
        #if os(macOS)
        return "macos"
        #else
        return "ios"
        #endif
    }

    /// Returns the bundled voice catalog, curated TTS presets, and recommended device tier plan.
    func voiceCatalog(
        platform: String? = Core.voicePlatform,
        memoryBytes: UInt64? = ProcessInfo.processInfo.physicalMemory,
        is32BitArm: Bool = false,
        hasHomeNode: Bool = false
    ) async throws -> VoiceCatalogReply {
        var fields: [String: Encodable & Sendable] = [
            "is_32bit_arm": is32BitArm,
            "has_home_node": hasHomeNode,
        ]
        if let platform { fields["platform"] = platform }
        if let memoryBytes { fields["memory_bytes"] = memoryBytes }
        return try await call(Command(.voiceCatalog, fields))
    }

    /// Reads this device's local voice settings (defaulting cleanly when unset).
    func voiceSettings() async throws -> VoiceSettings {
        try await call(Command(.voiceSettings), member: "settings")
    }

    /// Saves this device's local voice settings (passing `nil` resets to defaults).
    @discardableResult
    func setVoiceSettings(_ settings: VoiceSettings?) async throws -> VoiceSettings {
        if let settings {
            return try await call(Command(.setVoiceSettings, ["settings": settings]), member: "settings")
        }
        return try await call(Command(.setVoiceSettings, ["settings": VoiceNull()]), member: "settings")
    }

    /// Returns up to 64 sanitized household entity names for local STT keyterm biasing.
    func voiceKeyterms() async throws -> [String] {
        try await call(Command(.voiceKeyterms), member: "keyterms")
    }

    /// Strips `<think>` and visual Markdown syntax and splits visible Ask prose into TTS sentences.
    func voicePrepareSpoken(
        _ text: String, finish: Bool = true, previous: String? = nil
    ) async throws -> VoiceSpokenReply {
        var fields: [String: Encodable & Sendable] = ["text": text, "finish": finish]
        if let previous, !previous.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            fields["previous"] = previous
        }
        return try await call(Command(.voicePrepareSpoken, fields))
    }
}

private struct VoiceNull: Encodable, Sendable {
    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encodeNil()
    }
}
