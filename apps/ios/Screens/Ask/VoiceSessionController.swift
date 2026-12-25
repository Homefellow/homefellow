import Foundation
import Observation

// Bidirectional local Voice Mode coordinator for iOS, iPadOS, and macOS (parity with Android
// `VoiceSessionController.kt`):
// - Full-duplex audio capture & playback (`VoiceAudioIO`) with hardware AEC
// - Silero VAD v5 + "Hey Homefellow" wake word + Moonshine/Parakeet STT + Pocket TTS (`VoiceAudioRuntime`)
// - Streaming sentence-by-sentence read-aloud during Ask replies
// - Instant barge-in cancellation when the user starts talking over TTS
// - Short follow-up window after Ask finishes speaking

/// Current phase of an Ask Voice Mode turn.
enum VoiceTurnPhase: Equatable, Sendable {
    case idle
    case armedWakeWord
    case listening
    case transcribing
    case thinking
    case speaking
    case error(String)
}

/// Resolved filesystem paths for installed on-device voice models.
struct VoiceAssetPaths: Equatable, Sendable {
    var vadPath: String?
    var kwsDir: String?
    var sttDir: String?
    var ttsDir: String?
    var sequentialUnload: Bool = false

    var hasStt: Bool { !(sttDir ?? "").isEmpty }
    var hasTts: Bool { !(ttsDir ?? "").isEmpty }
    var hasWakeWord: Bool { !(vadPath ?? "").isEmpty && !(kwsDir ?? "").isEmpty }

    @MainActor
    static func resolve(
        plan: VoicePlan?,
        catalog: [VoiceModelEntry] = VoiceModelEntry.bundled,
        installedIds: Set<String>? = nil
    ) -> VoiceAssetPaths {
        let present = installedIds ?? VoicePackDownloader.shared.installedIds
        let entries = plan.map { VoicePackPlanner.entries(for: $0, in: catalog) }
            ?? VoicePackPlanner.defaultEntries(in: catalog)
        func pathFor(_ role: VoiceRole) -> String? {
            guard let entry = entries.first(where: { $0.role == role }),
                  present.contains(entry.id) else { return nil }
            let url = VoicePackDownloader.installedPath(for: entry)
            return FileManager.default.fileExists(atPath: url.path) ? url.path : nil
        }
        return VoiceAssetPaths(
            vadPath: pathFor(.vad),
            kwsDir: pathFor(.kws),
            sttDir: pathFor(.stt),
            ttsDir: pathFor(.tts),
            sequentialUnload: plan?.sequentialUnload ?? false
        )
    }
}

/// Bidirectional local voice controller wired into `AskChatView` and `AskSession`.
@MainActor
@Observable
final class VoiceSessionController {
    private(set) var phase: VoiceTurnPhase = .idle
    private(set) var audioLevel: Float = 0
    private(set) var wakePhrase: String = "Hey Homefellow"
    private(set) var lastTranscript: String = ""
    private(set) var voiceTurnActive: Bool = false

    var isTurnActive: Bool {
        switch phase {
        case .listening, .transcribing, .thinking, .speaking: true
        default: false
        }
    }

    var statusText: String {
        switch phase {
        case .idle: ""
        case .armedWakeWord: "Listening for \"\(wakePhrase)\""
        case .listening: "Listening…"
        case .transcribing: "Understanding…"
        case .thinking: "Thinking…"
        case .speaking: "Speaking — talk anytime to interrupt"
        case .error(let msg): msg
        }
    }

    @ObservationIgnored private let runtime: VoiceAudioRuntime
    @ObservationIgnored private let audioIO: VoiceAudioIO
    @ObservationIgnored private let systemTts: VoiceSystemTts?
    @ObservationIgnored private let prepareSpoken: @Sendable (String, Bool, String?) async throws -> [String]

    @ObservationIgnored private var settings: VoiceSettings = .defaults
    @ObservationIgnored private var assets: VoiceAssetPaths = VoiceAssetPaths()
    @ObservationIgnored private var transcriptCallback: (@MainActor (String) -> Void)?

    @ObservationIgnored private var preRoll: [[Float]] = []
    @ObservationIgnored private var utterance: [[Float]] = []
    @ObservationIgnored private var utteranceSamples: Int = 0
    @ObservationIgnored private var speechDetected: Bool = false
    @ObservationIgnored private var silenceFramesSinceListen: Int = 0
    @ObservationIgnored private var bargeInSpeechFrames: Int = 0

    @ObservationIgnored private var captureRevision: UInt64 = 0
    @ObservationIgnored private var audioRevision: UInt64 = 0
    @ObservationIgnored private var pendingSpeech: (text: String, finish: Bool)?
    @ObservationIgnored private var lastPrepared: String?
    @ObservationIgnored private var preparing: Task<Void, Never>?
    @ObservationIgnored private var ttsContinuation: AsyncStream<(String, UInt64)>.Continuation?
    @ObservationIgnored private var ttsConsumerTask: Task<Void, Never>?
    @ObservationIgnored private var followUpTask: Task<Void, Never>?
    @ObservationIgnored private var transcribeTask: Task<Void, Never>?

    private static let preRollFrames = 16 // ~512 ms at 32 ms/frame
    private static let bargeInFrames = 3 // ~96 ms of speech while TTS plays
    private static let initialSilenceTimeoutFrames = 188 // ~6 s quiet wait before resting
    private static let maxUtteranceSamples = 16_000 * 30 // 30 s cap

    init(
        runtime: VoiceAudioRuntime = RustVoiceAudioRuntime(),
        audioIO: VoiceAudioIO = AVVoiceAudioIO(),
        systemTts: VoiceSystemTts? = nil,
        prepareSpoken: @escaping @Sendable (String, Bool, String?) async throws -> [String]
    ) {
        self.runtime = runtime
        self.audioIO = audioIO
        self.systemTts = systemTts
        self.prepareSpoken = prepareSpoken
    }

    private func capture() -> Bool {
        audioRevision &+= 1
        let revision = audioRevision
        return audioIO.startCapture { [weak self] frame, rms in
            Task { @MainActor [weak self] in
                guard let self, self.audioRevision == revision else { return }
                self.onAudioFrame(frame, rmsLevel: rms)
            }
        }
    }

    func configure(settings: VoiceSettings, assets: VoiceAssetPaths) {
        let changed = self.assets != assets || self.settings.wakeWordEnabled != settings.wakeWordEnabled ||
            self.settings.wakePhrase != settings.wakePhrase
        if changed && (transcriptCallback != nil || isTurnActive || preparing != nil) {
            releaseAll()
        }
        self.settings = settings
        self.assets = assets
        self.wakePhrase = settings.wakePhrase
    }

    /// Arms always-local foreground `"Hey Homefellow"` wake-word detection (~20 MB RAM).
    @discardableResult
    func startWakeWord(onTranscript: @escaping @MainActor (String) -> Void) -> Bool {
        captureRevision &+= 1
        transcriptCallback = onTranscript
        guard assets.hasWakeWord, assets.hasStt else { return false }
        let st = runtime.status()
        guard st.available else { return false }

        do {
            if !st.vadLoaded, let vad = assets.vadPath { try runtime.loadVad(modelPath: vad) }
            if !st.kwsLoaded, let kws = assets.kwsDir { try runtime.loadKws(modelDir: kws, phrase: settings.wakePhrase) }
        } catch {
            phase = .error("Couldn't load the local wake word.")
            return false
        }

        resetBuffers()
        let started = capture()
        guard started else {
            let detail = audioIO.lastStartError
            phase = .error(detail.map { "Couldn't open the microphone (\($0))." } ?? "Allow microphone access to listen.")
            return false
        }
        phase = .armedWakeWord
        voiceTurnActive = false
        return true
    }

    /// Async wake-word arming: checks real OS microphone permission first and loads models off the main thread.
    @discardableResult
    func startWakeWordAsync(onTranscript: @escaping @MainActor (String) -> Void) async -> Bool {
        captureRevision &+= 1
        transcriptCallback = onTranscript
        guard assets.hasWakeWord, assets.hasStt else { return false }
        let st = runtime.status()
        guard st.available else { return false }

        let revision = captureRevision
        let permitted = await audioIO.requestMicrophoneAccess()
        guard !Task.isCancelled, revision == captureRevision else { return false }
        guard permitted else {
            phase = .error("Allow microphone access in System Settings to listen.")
            return false
        }

        let rt = runtime
        let vadPath = !st.vadLoaded ? assets.vadPath : nil
        let kwsDir = !st.kwsLoaded ? assets.kwsDir : nil
        let wakePhrase = settings.wakePhrase
        let loaded = await Task.detached(priority: .userInitiated) {
            do {
                if let vadPath { try rt.loadVad(modelPath: vadPath) }
                if let kwsDir { try rt.loadKws(modelDir: kwsDir, phrase: wakePhrase) }
                return true
            } catch {
                return false
            }
        }.value
        guard !Task.isCancelled, revision == captureRevision else { return false }
        guard loaded else {
            phase = .error("Couldn't load the local wake word.")
            return false
        }

        resetBuffers()
        let started = capture()
        guard started else {
            let detail = audioIO.lastStartError ?? "no input device"
            phase = .error("Couldn't open the microphone (\(detail)).")
            return false
        }
        phase = .armedWakeWord
        voiceTurnActive = false
        return true
    }

    /// Starts an immediate tap-to-talk voice turn (interrupting any active TTS playback).
    @discardableResult
    func startTapToTalk(onTranscript: @escaping @MainActor (String) -> Void) -> Bool {
        captureRevision &+= 1
        transcriptCallback = onTranscript
        followUpTask?.cancel()
        stopTtsInternal()

        let st = runtime.status()
        guard st.available else {
            phase = .error("Voice conversations aren't available in this version of Homefellow.")
            return false
        }
        guard assets.hasStt else {
            phase = .error("Download the voice pack in Settings first.")
            return false
        }

        do {
            if !st.vadLoaded, let vad = assets.vadPath { try runtime.loadVad(modelPath: vad) }
            if !st.sttLoaded, let stt = assets.sttDir { try runtime.loadStt(modelDir: stt) }
        } catch {
            phase = .error("Couldn't load the local voice models.")
            return false
        }

        resetBuffers()
        let started = capture()
        guard started else {
            let detail = audioIO.lastStartError
            phase = .error(detail.map { "Couldn't open the microphone (\($0))." } ?? "Allow microphone access to talk to Ask.")
            return false
        }
        phase = .listening
        voiceTurnActive = true
        return true
    }

    /// Async tap-to-talk entry point: requests real OS mic permission, loads STT/VAD off the main thread,
    /// and never blames microphone permission if the underlying audio hardware fails.
    @discardableResult
    func startTapToTalkAsync(onTranscript: @escaping @MainActor (String) -> Void) async -> Bool {
        captureRevision &+= 1
        transcriptCallback = onTranscript
        followUpTask?.cancel()
        stopTtsInternal()

        let st = runtime.status()
        guard st.available else {
            phase = .error("Voice conversations aren't available in this version of Homefellow.")
            return false
        }
        guard assets.hasStt else {
            phase = .error("Download the voice pack in Settings first.")
            return false
        }

        let revision = captureRevision
        let permitted = await audioIO.requestMicrophoneAccess()
        guard !Task.isCancelled, revision == captureRevision else { return false }
        guard permitted else {
            phase = .error("Allow microphone access in System Settings to talk to Ask.")
            return false
        }

        // Show Listening immediately while any unloaded local model warms on a background thread.
        resetBuffers()
        phase = .listening
        voiceTurnActive = true

        let rt = runtime
        let vadPath = !st.vadLoaded ? assets.vadPath : nil
        let sttDir = !st.sttLoaded ? assets.sttDir : nil
        if vadPath != nil || sttDir != nil {
            let loaded = await Task.detached(priority: .userInitiated) {
                do {
                    if let vadPath { try rt.loadVad(modelPath: vadPath) }
                    if let sttDir { try rt.loadStt(modelDir: sttDir) }
                    return true
                } catch {
                    return false
                }
            }.value
            guard !Task.isCancelled, revision == captureRevision else { return false }
            guard loaded else {
                phase = .error("Couldn't load the local voice models.")
                voiceTurnActive = false
                return false
            }
        }

        guard !Task.isCancelled, revision == captureRevision, phase == .listening else { return false }

        let started = capture()
        guard started else {
            let detail = audioIO.lastStartError ?? "no input device"
            phase = .error("Couldn't open the microphone (\(detail)).")
            voiceTurnActive = false
            return false
        }
        return true
    }

    /// Manually finishes listening right now and transcribes whatever was spoken.
    func stopListeningAndTranscribe() {
        guard phase == .listening else { return }
        let pcm = drainUtterance()
        guard !pcm.isEmpty else {
            finishToRestingPhase()
            return
        }
        transcribeUtterance(pcm)
    }

    /// Cancels listening, transcription, or spoken playback immediately.
    func cancelTurn() {
        captureRevision &+= 1
        followUpTask?.cancel()
        transcribeTask?.cancel()
        stopTtsInternal()
        resetBuffers()
        finishToRestingPhase()
    }

    /// Marks a turn as started via typing (so `ReadAloud.voiceTurns` stays quiet).
    func onTextTurnStarted() {
        stopTtsInternal()
        voiceTurnActive = false
    }

    private var canSpeakLocally: Bool {
        (assets.hasTts && runtime.status().available) || systemTts != nil
    }

    func onAskPartial(_ text: String) {
        guard shouldSpeakThisTurn, canSpeakLocally, !text.isEmpty else { return }
        prepare(text, finish: false)
    }

    func onAskDone(_ text: String) {
        guard shouldSpeakThisTurn, canSpeakLocally else {
            if phase == .thinking { finishToRestingPhase() }
            return
        }
        prepare(text, finish: true)
    }

    /// Each buffer is cumulative. While the core is busy, retain just the
    /// latest update. Rust knows which sentences were complete last time.
    private func prepare(_ text: String, finish: Bool) {
        pendingSpeech = (text, finish)
        guard preparing == nil else { return }
        ensureTtsConsumerRunning()
        let generation = audioIO.currentGeneration()
        preparing = Task { @MainActor [weak self] in
            guard let self else { return }
            while let update = self.pendingSpeech {
                self.pendingSpeech = nil
                let chunks = try? await self.prepareSpoken(update.text, update.finish, self.lastPrepared)
                guard !Task.isCancelled, generation == self.audioIO.currentGeneration() else { return }
                if let chunks {
                    self.lastPrepared = update.text
                    for chunk in chunks where !chunk.isEmpty {
                        self.ttsContinuation?.yield((chunk, generation))
                    }
                }
                if update.finish {
                    self.lastPrepared = nil
                    self.ttsContinuation?.yield(("", generation))
                }
            }
            self.preparing = nil
        }
    }

    /// Releases microphone, speaker, and all resident voice models (e.g. app backgrounded).
    func releaseAll() {
        captureRevision &+= 1
        audioRevision &+= 1
        transcriptCallback = nil
        lastTranscript = ""
        followUpTask?.cancel()
        transcribeTask?.cancel()
        stopTtsInternal()
        audioIO.release()
        runtime.releaseAll()
        resetBuffers()
        phase = .idle
        audioLevel = 0
        voiceTurnActive = false
    }

    /// Processes one 16 kHz mono PCM frame (512 samples = 32 ms); exposed internally for unit tests.
    func onAudioFrame(_ samples: [Float], rmsLevel: Float) {
        audioLevel = rmsLevel

        switch phase {
        case .armedWakeWord:
            pushPreRoll(samples)
            if let heard = try? runtime.processWakeWord(pcm16k: samples), !heard.isEmpty {
                onWakeWordTriggered()
            }
        case .listening:
            let vad: VoiceVadState
            if assets.vadPath != nil {
                vad = (try? runtime.processVad(pcm16k: samples)) ?? .speech
            } else {
                vad = rmsLevel > 0.08 ? .speech : .silence
            }
            utterance.append(samples)
            utteranceSamples += samples.count

            var shouldTranscribe = false
            var timedOutQuiet = false
            switch vad {
            case .speech:
                speechDetected = true
                silenceFramesSinceListen = 0
            case .endOfSpeech:
                if speechDetected { shouldTranscribe = true }
            case .silence:
                silenceFramesSinceListen += 1
                if !speechDetected && silenceFramesSinceListen >= Self.initialSilenceTimeoutFrames {
                    timedOutQuiet = true
                }
            }
            if utteranceSamples >= Self.maxUtteranceSamples {
                shouldTranscribe = true
            }

            if shouldTranscribe {
                let pcm = drainUtterance()
                transcribeUtterance(pcm)
            } else if timedOutQuiet {
                resetBuffers()
                finishToRestingPhase()
            }
        case .speaking:
            // Full-duplex hardware AEC lets us detect interrupting speech for instant barge-in.
            pushPreRoll(samples)
            let vad: VoiceVadState = assets.vadPath != nil
                ? ((try? runtime.processVad(pcm16k: samples)) ?? .silence)
                : .silence
            if vad == .speech {
                bargeInSpeechFrames += 1
                if bargeInSpeechFrames >= Self.bargeInFrames {
                    interruptForBargeIn()
                }
            } else {
                bargeInSpeechFrames = 0
            }
        default:
            break
        }
    }

    private func onWakeWordTriggered() {
        followUpTask?.cancel()
        let st = runtime.status()
        if !st.sttLoaded, let stt = assets.sttDir {
            do {
                try runtime.loadStt(modelDir: stt)
            } catch {
                phase = .error("Couldn't load speech recognition.")
                return
            }
        }
        utterance = preRoll
        utteranceSamples = preRoll.reduce(0) { $0 + $1.count }
        speechDetected = false
        silenceFramesSinceListen = 0
        phase = .listening
        voiceTurnActive = true
    }

    private func interruptForBargeIn() {
        stopTtsInternal()
        bargeInSpeechFrames = 0
        let st = runtime.status()
        if !st.sttLoaded, let stt = assets.sttDir {
            try? runtime.loadStt(modelDir: stt)
        }
        utterance = preRoll
        utteranceSamples = preRoll.reduce(0) { $0 + $1.count }
        speechDetected = true
        silenceFramesSinceListen = 0
        phase = .listening
        voiceTurnActive = true
    }

    private func transcribeUtterance(_ pcm: [Float]) {
        guard !pcm.isEmpty else {
            finishToRestingPhase()
            return
        }
        phase = .transcribing
        transcribeTask?.cancel()
        let rt = runtime
        let seqUnload = assets.sequentialUnload
        transcribeTask = Task { @MainActor [weak self] in
            let text = await Task.detached(priority: .userInitiated) {
                let raw = (try? rt.transcribe(pcm16k: pcm)) ?? ""
                if seqUnload { rt.unloadStt() }
                return raw.trimmingCharacters(in: .whitespacesAndNewlines)
            }.value
            guard let self, !Task.isCancelled else { return }
            guard !text.isEmpty else {
                self.finishToRestingPhase()
                return
            }
            self.lastPrepared = nil
            self.lastTranscript = text
            self.phase = .thinking
            self.voiceTurnActive = true
            self.transcriptCallback?(text)
        }
    }

    private func ensureTtsConsumerRunning() {
        guard ttsConsumerTask == nil else { return }
        let (stream, continuation) = AsyncStream<(String, UInt64)>.makeStream()
        ttsContinuation = continuation
        let rt = runtime
        let io = audioIO

        ttsConsumerTask = Task { @MainActor [weak self] in
            for await (chunk, generation) in stream {
                guard let self, !Task.isCancelled else { return }
                guard generation == io.currentGeneration() else { continue }
                if chunk.isEmpty {
                    if generation == io.currentGeneration() {
                        self.scheduleFollowUpOrRest()
                    }
                    continue
                }
                if self.assets.hasTts && rt.status().available {
                    let st = rt.status()
                    if !st.ttsLoaded, let ttsDir = self.assets.ttsDir {
                        let loaded = await Task.detached(priority: .userInitiated) {
                            (try? rt.loadTts(modelDir: ttsDir)) != nil
                        }.value
                        if !loaded { continue }
                    }
                    guard generation == io.currentGeneration() else { continue }
                    self.bargeInSpeechFrames = 0
                    self.phase = .speaking
                    let voiceId = self.settings.voiceId
                    let speed = Float(self.settings.speechRate)
                    await Task.detached(priority: .userInitiated) {
                        try? rt.synthesizeStream(
                            text: chunk,
                            voiceId: voiceId,
                            speed: speed,
                            generation: generation
                        ) { samples, sampleRateHz, chunkGen in
                            if chunkGen != io.currentGeneration() {
                                return false
                            }
                            io.enqueuePlayback(samples: samples, sampleRateHz: sampleRateHz, generation: chunkGen)
                            return chunkGen == io.currentGeneration()
                        }
                    }.value
                } else if let fallback = self.systemTts {
                    self.bargeInSpeechFrames = 0
                    self.phase = .speaking
                    fallback.speak(chunk, speechRate: Float(self.settings.speechRate))
                }
            }
        }
    }

    private func stopTtsInternal() {
        runtime.cancelTts()
        systemTts?.stop()
        audioIO.flushPlayback()
        ttsContinuation?.finish()
        ttsContinuation = nil
        ttsConsumerTask?.cancel()
        ttsConsumerTask = nil
        preparing?.cancel()
        preparing = nil
        pendingSpeech = nil
        lastPrepared = nil
    }

    private func scheduleFollowUpOrRest() {
        let secs = settings.followUpWindowSecs
        if voiceTurnActive && secs > 0 && assets.hasStt {
            let st = runtime.status()
            if !st.sttLoaded, let stt = assets.sttDir {
                try? runtime.loadStt(modelDir: stt)
            }
            resetBuffers()
            phase = .listening
            followUpTask?.cancel()
            followUpTask = Task { @MainActor [weak self] in
                try? await Task.sleep(for: .seconds(secs))
                guard let self, !Task.isCancelled else { return }
                if self.phase == .listening && !self.speechDetected {
                    self.finishToRestingPhase()
                }
            }
        } else {
            finishToRestingPhase()
        }
    }

    private func finishToRestingPhase() {
        if settings.wakeWordEnabled && assets.hasWakeWord && assets.hasStt {
            phase = .armedWakeWord
            audioLevel = 0
            voiceTurnActive = false
        } else {
            audioRevision &+= 1
            audioIO.stopCapture()
            phase = .idle
            audioLevel = 0
            voiceTurnActive = false
        }
    }

    private var shouldSpeakThisTurn: Bool {
        switch settings.readAloud {
        case .off: false
        case .voiceTurns: voiceTurnActive
        case .always: true
        }
    }

    private func pushPreRoll(_ samples: [Float]) {
        if preRoll.count >= Self.preRollFrames { preRoll.removeFirst() }
        preRoll.append(samples)
    }

    private func resetBuffers() {
        utterance.removeAll(keepingCapacity: true)
        utteranceSamples = 0
        speechDetected = false
        silenceFramesSinceListen = 0
        bargeInSpeechFrames = 0
    }

    private func drainUtterance() -> [Float] {
        guard utteranceSamples > 0 else { return [] }
        var out: [Float] = []
        out.reserveCapacity(utteranceSamples)
        for chunk in utterance { out.append(contentsOf: chunk) }
        utterance.removeAll(keepingCapacity: true)
        utteranceSamples = 0
        speechDetected = false
        silenceFramesSinceListen = 0
        return out
    }
}
