import Foundation
import Observation

/// A voice session follows one visible conversation. Keep the hardware
/// and the wake-word permission check shared by both chats and Family Screen.
@MainActor
@Observable
final class LocalVoice {
    var controller: VoiceSessionController?
    @ObservationIgnored private var revision: UInt64 = 0

    func close() {
        revision &+= 1
        controller?.releaseAll()
        controller = nil
    }

    func configure(
        _ store: HomeStore, createIfNeeded: Bool, armWakeWord: Bool,
        onTranscript: @escaping @MainActor (String) -> Void
    ) async {
        guard RustVoiceAudioRuntime.available else { return }
        revision &+= 1
        let request = revision
        let access = store.accessGeneration
        let settings = try? await store.read { try await $0.voiceSettings() }
        let catalog = try? await store.read { try await $0.voiceCatalog() }
        let pack = VoicePackDownloader.shared
        await pack.refreshInstalledAsync()
        guard !Task.isCancelled, request == revision else { return }
        guard let settings, access == store.accessGeneration else { close(); return }
        let assets = VoiceAssetPaths.resolve(
            plan: catalog?.plan, catalog: catalog?.models ?? VoiceModelEntry.bundled,
            installedIds: pack.installedIds
        )
        let shouldWake = armWakeWord && settings.wakeWordEnabled && assets.hasWakeWord && assets.hasStt
        guard createIfNeeded || controller != nil || shouldWake else { return }

        if controller == nil {
            controller = VoiceSessionController(systemTts: AppleSystemTts()) { text, finish, previous in
                try await store.read {
                    try await $0.voicePrepareSpoken(text, finish: finish, previous: previous)
                }.chunks
            }
        }
        guard let controller else { return }
        controller.configure(settings: settings, assets: assets)
        if AVVoiceAudioIO.microphoneDenied {
            controller.releaseAll()
        } else if shouldWake && controller.phase == .idle {
            await controller.startWakeWordAsync(onTranscript: onTranscript)
        }
    }
}
