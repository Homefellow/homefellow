import AVFoundation
import Foundation
import Speech

enum SpeechEngine: String, Sendable {
    case transcriber = "SpeechAnalyzer: SpeechTranscriber"
    case dictation = "SpeechAnalyzer: DictationTranscriber"

    var moduleName: String {
        switch self {
        case .transcriber: return "SpeechTranscriber"
        case .dictation: return "DictationTranscriber"
        }
    }
}

/// Apple on-device speech for Ask, Lists and the Family Screen. Only the
/// microphone permission and audio session differ between platforms.
/// Closing a listener invalidates pending permission and model requests.
@MainActor
final class OnDeviceSpeech: SpeechRecogniser {
    private var current: UUID?
    private var output: AsyncStream<SpeechEvent>.Continuation?
    private var stopAudio: (() -> Void)?
    private var endAnalysis: ((_ keepWords: Bool) async -> Void)?

    static func engine() async -> (SpeechEngine, Locale)? {
        guard #available(iOS 26, macOS 26, *) else { return nil }
        if SpeechTranscriber.isAvailable, let locale = await SpeechTranscriber.supportedLocale(equivalentTo: Locale.current) {
            return (.transcriber, locale)
        }
        if let locale = await DictationTranscriber.supportedLocale(equivalentTo: Locale.current) {
            return (.dictation, locale)
        }
        return nil
    }

    func available() async -> Bool { await Self.engine() != nil }

    private func require(_ id: UUID) throws {
        try Task.checkCancellation()
        guard id == current else { throw CancellationError() }
    }

    func start(vocabulary: [String]) async throws -> AsyncStream<SpeechEvent> {
        guard #available(iOS 26, macOS 26, *), current == nil else { throw CancellationError() }
        try Task.checkCancellation()
        let id = UUID()
        current = id
        let (stream, events) = AsyncStream<SpeechEvent>.makeStream()
        output = events
        events.onTermination = { [weak self] reason in
            if case .cancelled = reason {
                Task { @MainActor in await self?.finish(id, keepWords: false) }
            }
        }
        do {
            #if os(macOS)
            let allowed = await AVCaptureDevice.requestAccess(for: .audio)
            #else
            let allowed = await AVAudioApplication.requestRecordPermission()
            #endif
            try require(id)
            guard allowed, let (kind, locale) = await Self.engine() else { throw CancellationError() }
            try require(id)
            switch kind {
            case .transcriber:
                let module = SpeechTranscriber(locale: locale, transcriptionOptions: [], reportingOptions: [.volatileResults], attributeOptions: [])
                try await run(module, id: id, vocabulary: vocabulary, continuation: events) { yield in
                    for try await r in module.results { yield(String(r.text.characters), r.isFinal) }
                }
            case .dictation:
                let module = DictationTranscriber(locale: locale, contentHints: [.shortForm], transcriptionOptions: [], reportingOptions: [.volatileResults], attributeOptions: [])
                try await run(module, id: id, vocabulary: vocabulary, continuation: events) { yield in
                    for try await r in module.results { yield(String(r.text.characters), r.isFinal) }
                }
            }
            return stream
        } catch {
            await finish(id, keepWords: false)
            throw error
        }
    }

    @available(iOS 26, macOS 26, *)
    private func run(_ module: some SpeechModule, id: UUID, vocabulary: [String], continuation: AsyncStream<SpeechEvent>.Continuation,
                     results: @escaping @MainActor (_ yield: (String, Bool) -> Void) async throws -> Void) async throws {
        if let request = try await AssetInventory.assetInstallationRequest(supporting: [module]) {
            try require(id)
            continuation.yield(.preparing(nil))
            try await request.downloadAndInstall()
        }
        try require(id)
        let analyzer = SpeechAnalyzer(modules: [module])
        if !vocabulary.isEmpty {
            let context = AnalysisContext()
            context.contextualStrings[.general] = vocabulary
            try? await analyzer.setContext(context)
        }
        guard let format = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [module]) else { throw CancellationError() }
        try require(id)
        let (input, feed) = AsyncStream<AnalyzerInput>.makeStream()
        try await analyzer.start(inputSequence: input)
        guard current == id, !Task.isCancelled else {
            feed.finish()
            await analyzer.cancelAndFinishNow()
            throw CancellationError()
        }
        endAnalysis = { keepWords in
            feed.finish()
            if keepWords {
                do { try await analyzer.finalizeAndFinishThroughEndOfInput() }
                catch {
                    await analyzer.cancelAndFinishNow()
                    continuation.finish()
                }
            } else {
                await analyzer.cancelAndFinishNow()
            }
        }

        // Acquire audio only after the language model is ready. Install
        // each cleanup before attempting the next fallible step.
        #if !os(macOS)
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.record, mode: .measurement, options: .duckOthers)
        try session.setActive(true, options: .notifyOthersOnDeactivation)
        stopAudio = { try? session.setActive(false, options: .notifyOthersOnDeactivation) }
        #endif
        let engine = AVAudioEngine()
        let mic = engine.inputNode.outputFormat(forBus: 0)
        guard mic.channelCount > 0, mic.sampleRate > 0,
              let converter = AVAudioConverter(from: mic, to: format) else { throw CancellationError() }
        engine.inputNode.installTap(onBus: 0, bufferSize: 2048, format: mic) { buffer, _ in
            continuation.yield(.level(Self.level(of: buffer)))
            let frames = AVAudioFrameCount(Double(buffer.frameLength) * format.sampleRate / mic.sampleRate) + 1
            guard let out = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: frames) else { return }
            var given = false
            _ = converter.convert(to: out, error: nil) { _, status in
                if given { status.pointee = .noDataNow; return nil }
                given = true
                status.pointee = .haveData
                return buffer
            }
            feed.yield(AnalyzerInput(buffer: out))
        }
        let releaseSession = stopAudio
        stopAudio = {
            engine.inputNode.removeTap(onBus: 0)
            engine.stop()
            releaseSession?()
        }
        engine.prepare()
        try engine.start()
        continuation.yield(.words(final: "", guess: ""))
        Task { @MainActor [weak self] in
            var final = ""
            do {
                try await results { text, isFinal in
                    if isFinal {
                        final = [final, text].filter { !$0.isEmpty }.joined(separator: " ")
                        continuation.yield(.words(final: final, guess: ""))
                    } else {
                        continuation.yield(.words(final: final, guess: text))
                    }
                }
            } catch {
                continuation.yield(.failed)
            }
            continuation.finish()
            self?.release(id)
        }
    }

    func stop() async {
        if let current { await finish(current, keepWords: true) }
    }

    func cancel() async {
        if let current { await finish(current, keepWords: false) }
    }

    /// Detach once, before awaiting the analyser. Stop and closing the sheet
    /// can arrive together. Neither may remove a later listener's tap.
    private func release(_ id: UUID) {
        guard id == current else { return }
        current = nil
        stopAudio?()
        stopAudio = nil
        output = nil
        endAnalysis = nil
    }

    private func finish(_ id: UUID, keepWords: Bool) async {
        guard current == id else { return }
        let end = endAnalysis
        let events = output
        release(id)
        if !keepWords || end == nil { events?.finish() }
        await end?(keepWords)
    }

    /// How loud a buffer is, 0 to 1.
    nonisolated private static func level(of buffer: AVAudioPCMBuffer) -> Double {
        guard let data = buffer.floatChannelData?[0], buffer.frameLength > 0 else { return 0 }
        var sum: Float = 0
        for i in 0..<Int(buffer.frameLength) { sum += data[i] * data[i] }
        let rms = sqrt(sum / Float(buffer.frameLength))
        return Double(min(1, rms * 12))
    }
}
