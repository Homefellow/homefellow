import SwiftUI

#if DEBUG
/// Talking with Ask, for the walk-through (`-HFMacSnapshotExtras 1`): the stage in each phase of a turn (drawn at
/// one held moment, from a scene made by hand: the preview home answers no voice), the ready pill and what went
/// wrong on Ask's welcome, the turn's bar, and what the Voice button says before the voice pack is here.
@MainActor
enum MacVoiceSnapshots {
    static func capture(store: HomeStore, router: MacRouter, snapshot: (String, CGSize?, AnyView) async -> Void) async {
        let household = store.household?.name
        let pet = store.lists.animals.first
        let petID = pet?.id ?? "b15c0000000000000000000000000001"
        let petName = pet?.name ?? "Biscuit"
        let today = store.today
        let question = "When was \(petName) last groomed?"
        let page = LookedUp(lookup: "entity_page", asked: petName, matched: nil, entity: petID, name: petName, from: nil, to: nil, found: true)
        let weekend = LookedUp(lookup: "whats_on", asked: "this weekend", matched: nil, entity: nil, name: nil, from: today.adding(days: 1),
                               to: today.adding(days: 2), found: true)
        let todos = LookedUp(lookup: "todos", asked: petName, matched: nil, entity: petID, name: petName, from: nil, to: nil, found: true)
        let chips = AskTrail.chips(done: [page, weekend], running: [todos], showNothing: false, today: today)
        let answer = "\(petName) was last groomed on October 3. The next grooming is the week of November 23, so it's worth booking it by November 14 with Paws & Claws."

        // The Ask place beside the sidebar: a new window's, the window's least, and a wide one's.
        let place = CGSize(width: MacWindowBounds.opens.width - MacShellView.sidebarWidth, height: MacWindowBounds.opens.height)
        let least = CGSize(width: MacWindowBounds.least.width - MacShellView.sidebarWidth, height: MacWindowBounds.least.height)
        func stage(_ scene: MacVoiceScene, level: Double = 0, at moment: Double) -> AnyView {
            AnyView(MacVoiceStage(scene: scene, level: { level }, store: store, underToolbar: true, still: moment, send: {}, stop: {}, chat: {}))
        }
        let listening = MacVoiceScene(phase: .listening, household: household)
        let thinking = MacVoiceScene(phase: .thinking, household: household, heard: question, chips: chips)
        let speaking = MacVoiceScene(phase: .speaking, household: household, heard: question, caption: MacVoiceCaption.words(answer))
        await snapshot("voice-listening", place, stage(listening, level: 0.65, at: 2.3))
        await snapshot("voice-understanding", place, stage(MacVoiceScene(phase: .understanding, household: household), at: 1.2))
        await snapshot("voice-thinking", place, stage(thinking, at: 3.4))
        await snapshot("voice-speaking", place, stage(speaking, at: 0.92))
        await snapshot("voice-listening-min", least, stage(listening, level: 0.65, at: 2.3))
        await snapshot("voice-thinking-min", least, stage(thinking, at: 3.4))
        await snapshot("voice-speaking-min", least, stage(speaking, at: 0.92))
        // Ask about, in the inspector: the stage over the chat itself.
        await snapshot("voice-speaking-narrow", CGSize(width: 360, height: 620),
                       AnyView(MacVoiceStage(scene: speaking, store: store, still: 0.92, send: {}, stop: {}, chat: {})))

        // Ask's welcome with "Hey Homefellow" ready, and with the microphone not allowed.
        func welcome(_ voice: VoiceSessionController) -> AnyView {
            AnyView(MacAskChat(session: MacAsk.session, store: store, router: router, dictation: MacAsk.dictation, onCard: true, welcome: true,
                               stagedVoice: voice)
                .macPage(sidebarShown: true)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(MacPalette.paper))
        }
        await snapshot("voice-armed", place, welcome(staged(.ready)))
        await snapshot("voice-error", place, welcome(staged(.noMicrophone)))
        await snapshot("voice-error-pack", CGSize(width: 680, height: 150), AnyView(
            MacVoiceTroubleCard(words: "Download the voice pack in Settings first.", retry: {}, openVoiceSettings: {}, dismiss: {})
                .padding(MacSpace.l).frame(maxWidth: .infinity, maxHeight: .infinity).background(MacPalette.paper)))

        // A turn carrying on over the written chat, and the Voice button before its download.
        let turn = staged(.listening)
        let link = MacVoiceLink()
        link.controller = turn
        link.chatChosen = true
        await snapshot("voice-turn-bar", CGSize(width: 680, height: 96), AnyView(
            MacVoiceTurnBar(controller: turn, link: link)
                .padding(MacSpace.l).frame(maxWidth: .infinity, maxHeight: .infinity).background(MacPalette.paper)))
        await snapshot("voice-needs-pack", CGSize(width: 300, height: 190), AnyView(MacVoiceNeedsPack {}))
    }

    private enum Staged { case ready, listening, noMicrophone }

    /// A voice already in a state, with nothing behind it: no microphone is opened and no model is read.
    private static func staged(_ state: Staged) -> VoiceSessionController {
        let controller = VoiceSessionController(runtime: MacVoiceShotRuntime(), audioIO: MacVoiceShotAudio(opens: state != .noMicrophone),
                                                prepareSpoken: { _, _, _ in [] })
        var settings = VoiceSettings.defaults
        settings.wakeWordEnabled = state == .ready
        controller.configure(settings: settings, assets: VoiceAssetPaths(vadPath: "vad", kwsDir: "kws", sttDir: "stt", ttsDir: nil))
        switch state {
        case .ready: controller.startWakeWord { _ in }
        case .listening, .noMicrophone: controller.startTapToTalk { _ in }
        }
        return controller
    }
}

/// A voice runtime that says it's here and does nothing.
private final class MacVoiceShotRuntime: VoiceAudioRuntime, @unchecked Sendable {
    func status() -> VoiceEngineState { VoiceEngineState(available: true, vadLoaded: true, kwsLoaded: true, sttLoaded: true, ttsLoaded: true) }
    func loadVad(modelPath: String) throws {}
    func loadKws(modelDir: String, phrase: String) throws {}
    func loadStt(modelDir: String) throws {}
    func loadTts(modelDir: String) throws {}
    func processVad(pcm16k: [Float]) throws -> VoiceVadState { .silence }
    func processWakeWord(pcm16k: [Float]) throws -> String? { nil }
    func transcribe(pcm16k: [Float]) throws -> String { "" }
    func synthesizeStream(text: String, voiceId: String, speed: Float, generation: UInt64,
                          onChunk: @escaping @Sendable ([Float], UInt32, UInt64) -> Bool) throws {}
    func cancelTts() {}
    func unloadStt() {}
    func unloadTts() {}
    func releaseAll() {}
}

/// A microphone that opens, or doesn't, and hears nothing.
private final class MacVoiceShotAudio: VoiceAudioIO, @unchecked Sendable {
    let opens: Bool
    init(opens: Bool) { self.opens = opens }
    func startCapture(onFrame: @escaping @Sendable ([Float], Float) -> Void) -> Bool { opens }
    func stopCapture() {}
    func enqueuePlayback(samples: [Float], sampleRateHz: UInt32, generation: UInt64) {}
    func flushPlayback() {}
    func currentGeneration() -> UInt64 { 0 }
    @discardableResult func advanceGeneration() -> UInt64 { 0 }
    func release() {}
}
#endif
