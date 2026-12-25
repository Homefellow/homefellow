import Darwin
import Foundation
import os

/// Keep the original per-device preferences when upgrading either app.
enum AskWorking {
    #if os(macOS)
    static let key = "mac.ask.showWorkings"
    #else
    static let key = "testing.askWorking"
    #endif
    static let shownByDefault = false
}

/// Device conditions and timings for a question. Rust accepts only short
/// diagnostic words and numbers. Never pass a question, name or reply.
enum AskLog {
    /// The file, in the folder above the models.
    static var file: URL { ModelDownloader.folder.deletingLastPathComponent().appending(path: "ask-log.jsonl") }

    /// Use the simulated hardware identifier when running on a simulator.
    static let machine: String = {
        #if os(macOS)
        var size = 0
        sysctlbyname("hw.model", nil, &size, nil, 0)
        guard size > 0 else { return "Mac" }
        var chars = [CChar](repeating: 0, count: size)
        sysctlbyname("hw.model", &chars, &size, nil, 0)
        return String(decoding: chars.prefix { $0 != 0 }.map { UInt8(bitPattern: $0) }, as: UTF8.self)
        #else
        if let simulated = ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] { return "simulator " + simulated }
        var u = utsname()
        uname(&u)
        return withUnsafeBytes(of: &u.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
        #endif
    }()

    static var thermal: String {
        switch ProcessInfo.processInfo.thermalState {
        case .nominal: "nominal"
        case .fair: "fair"
        case .serious: "serious"
        case .critical: "critical"
        @unknown default: "unknown"
        }
    }

    private static var availableMemory: Double {
        #if os(macOS)
        Double(MacAskMemory.available())
        #else
        Double(os_proc_available_memory())
        #endif
    }

    static func now() -> [String: AskLogValue] {
        let p = ProcessInfo.processInfo
        return [
            "phone": .word(machine),
            "memory_total": .number(Double(p.physicalMemory)),
            "memory_available": .number(availableMemory),
            "footprint": .number(Double(footprint())),
            "low_power": .flag(p.isLowPowerModeEnabled),
            "thermal": .word(thermal),
            "os": .word(p.operatingSystemVersionString.prefix(40).description),
        ]
    }

    @MainActor
    static func questionStarted(first: Bool, onDevice: Bool, store: HomeStore) {
        var note = now()
        note["phase"] = .word("question_start")
        note["first_since_launch"] = .flag(first)
        note["on_device"] = .flag(onDevice)
        write(note, store)
    }

    @MainActor
    static func questionEnded(seconds: TimeInterval?, ending: String, firstWords: TimeInterval? = nil, store: HomeStore) {
        var note = now()
        note["phase"] = .word("question_end")
        note["ending"] = .word(String(ending.prefix(32)))
        if let seconds { note["seconds"] = .number((seconds * 10).rounded() / 10) }
        // From the question to its first words on screen.
        if let firstWords { note["first_words_seconds"] = .number((firstWords * 10).rounded() / 10) }
        write(note, store)
    }

    /// Only the memory figures for the current phase.
    @MainActor
    static func memory(_ phase: String, store: HomeStore) {
        var note = now()
        note["phase"] = .word(phase)
        write(note, store)
    }

    /// The app's physical footprint in bytes.
    static func footprint() -> UInt64 {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<natural_t>.size)
        let kr = withUnsafeMutablePointer(to: &info) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count) }
        }
        return kr == KERN_SUCCESS ? info.phys_footprint : 0
    }

    @MainActor
    static func write(_ note: [String: AskLogValue], _ store: HomeStore) {
        let folder = ModelDownloader.folder
        Task.detached(priority: .utility) {
            _ = try? await store.read { try await $0.askLogNote(note, modelsFolder: folder) }
        }
    }
}
