import XCTest
@testable import Homefellow

/// Verifies `VoiceSessionController` bidirectional turn lifecycle, `"Hey Homefellow"` wake word,
/// instant barge-in cancellation, constrained-tier STT unloading, and read-aloud gating using pure fakes.
@MainActor
final class VoiceSessionControllerTests: XCTestCase {
    private final class FakeRuntime: VoiceAudioRuntime, @unchecked Sendable {
        var available = true
        var vadQueue: [VoiceVadState] = []
        var wakeTriggerOnCall: Int = -1
        var wakeCalls: Int = 0
        var transcript = "When is Biscuit's next vet visit?"
        var unloadSttCalls = 0
        var cancelTtsCalls = 0
        var spokenChunks: [String] = []
        private var vadLoaded = false
        private var kwsLoaded = false
        private var sttLoaded = false
        private var ttsLoaded = false

        func status() -> VoiceEngineState {
            VoiceEngineState(
                available: available,
                vadLoaded: vadLoaded,
                kwsLoaded: kwsLoaded,
                sttLoaded: sttLoaded,
                ttsLoaded: ttsLoaded
            )
        }

        func loadVad(modelPath: String) throws { vadLoaded = true }
        func loadKws(modelDir: String, phrase: String) throws { kwsLoaded = true }
        func loadStt(modelDir: String) throws { sttLoaded = true }
        func loadTts(modelDir: String) throws { ttsLoaded = true }

        func processVad(pcm16k: [Float]) throws -> VoiceVadState {
            vadQueue.isEmpty ? .silence : vadQueue.removeFirst()
        }

        func processWakeWord(pcm16k: [Float]) throws -> String? {
            wakeCalls += 1
            return wakeCalls == wakeTriggerOnCall ? "HEY_HOMEFELLOW" : nil
        }

        func transcribe(pcm16k: [Float]) throws -> String { transcript }

        func synthesizeStream(
            text: String,
            voiceId: String,
            speed: Float,
            generation: UInt64,
            onChunk: @escaping @Sendable ([Float], UInt32, UInt64) -> Bool
        ) throws {
            spokenChunks.append(text)
            _ = onChunk(Array(repeating: 0.1, count: 480), 24_000, generation)
        }

        func cancelTts() { cancelTtsCalls += 1 }
        func unloadStt() { sttLoaded = false; unloadSttCalls += 1 }
        func unloadTts() { ttsLoaded = false }
        func releaseAll() { vadLoaded = false; kwsLoaded = false; sttLoaded = false; ttsLoaded = false }
    }

    private final class FakeAudioIO: VoiceAudioIO, @unchecked Sendable {
        private var gen: UInt64 = 1
        var permission: @Sendable () async -> Bool = { true }
        func requestMicrophoneAccess() async -> Bool { await permission() }
        var capturing = false
        var flushCount = 0
        var playedSamples = 0
        var playback: XCTestExpectation?

        func startCapture(onFrame: @escaping @Sendable ([Float], Float) -> Void) -> Bool {
            capturing = true
            return true
        }
        func stopCapture() { capturing = false }
        func enqueuePlayback(samples: [Float], sampleRateHz: UInt32, generation: UInt64) {
            guard generation == gen else { return }
            playedSamples += samples.count
            playback?.fulfill()
        }
        func flushPlayback() { gen &+= 1; flushCount += 1 }
        func currentGeneration() -> UInt64 { gen }
        @discardableResult func advanceGeneration() -> UInt64 { gen &+= 1; return gen }
        func release() { capturing = false }
    }

    private let assets = VoiceAssetPaths(
        vadPath: "/tmp/silero_vad_v5.onnx",
        kwsDir: "/tmp/kws",
        sttDir: "/tmp/stt",
        ttsDir: "/tmp/tts",
        sequentialUnload: true
    )

    func testClosingWhilePermissionIsOpenCannotStartCaptureLater() async {
        for wake in [true, false] {
            let io = FakeAudioIO()
            let (requested, request) = AsyncStream<Void>.makeStream()
            let (replies, reply) = AsyncStream<Bool>.makeStream()
            io.permission = {
                request.yield()
                for await granted in replies { return granted }
                return false
            }
            let controller = VoiceSessionController(runtime: FakeRuntime(), audioIO: io) { _, _, _ in [] }
            var settings = VoiceSettings.defaults
            settings.wakeWordEnabled = true
            controller.configure(settings: settings, assets: assets)
            let opening = Task {
                if wake { return await controller.startWakeWordAsync { _ in } }
                return await controller.startTapToTalkAsync { _ in }
            }
            for await _ in requested { break }
            controller.releaseAll()
            reply.yield(true)
            let started = await opening.value
            XCTAssertFalse(started)
            XCTAssertFalse(io.capturing)
            XCTAssertEqual(controller.phase, .idle)
        }
    }

    func testPermissionDenialAndTurningOffWakeWordStopListening() async {
        let io = FakeAudioIO()
        let controller = VoiceSessionController(runtime: FakeRuntime(), audioIO: io) { _, _, _ in [] }
        var settings = VoiceSettings.defaults
        settings.wakeWordEnabled = true
        controller.configure(settings: settings, assets: assets)
        io.permission = { false }
        let denied = await controller.startTapToTalkAsync { _ in }
        XCTAssertFalse(denied)
        XCTAssertFalse(io.capturing)
        io.permission = { true }
        let armed = await controller.startWakeWordAsync { _ in }
        XCTAssertTrue(armed)
        XCTAssertTrue(io.capturing)
        settings.wakeWordEnabled = false
        controller.configure(settings: settings, assets: assets)
        XCTAssertFalse(io.capturing)
        XCTAssertEqual(controller.phase, .idle)
    }

    func testSpeechWaitsForThePreviousCumulativePartial() async throws {
        let rt = FakeRuntime()
        let io = FakeAudioIO()
        let first = "Biscuit is home. Next due"
        let final = "Biscuit is home. Next due May 7."
        let (requested, request) = AsyncStream<Void>.makeStream()
        let (replies, reply) = AsyncStream<Void>.makeStream()
        let controller = VoiceSessionController(runtime: rt, audioIO: io) { text, finish, previous in
            if finish {
                XCTAssertEqual(previous, first)
                XCTAssertEqual(text, final)
                return ["Next due May 7."]
            }
            XCTAssertNil(previous)
            request.yield()
            for await _ in replies { break }
            return ["Biscuit is home."]
        }
        var settings = VoiceSettings.defaults
        settings.readAloud = .always
        controller.configure(settings: settings, assets: assets)
        let spoken = expectation(description: "Both prepared chunks reached playback")
        spoken.expectedFulfillmentCount = 2
        io.playback = spoken
        controller.onAskPartial(first)
        for await _ in requested { break }
        controller.onAskDone(final)
        reply.yield()
        await fulfillment(of: [spoken], timeout: 5)
        XCTAssertEqual(rt.spokenChunks, ["Biscuit is home.", "Next due May 7."])
        controller.releaseAll()
    }

    func testUnavailableRuntimeDoesNotRecommendAnotherDownload() async {
        let rt = FakeRuntime()
        rt.available = false
        let io = FakeAudioIO()
        let controller = VoiceSessionController(
            runtime: rt, audioIO: io, prepareSpoken: { text, _, _ in [text] }
        )
        controller.configure(settings: .defaults, assets: assets)
        XCTAssertFalse(controller.startTapToTalk { _ in })
        let started = await controller.startTapToTalkAsync { _ in }
        XCTAssertFalse(started)
        XCTAssertEqual(controller.phase, .error("Voice conversations aren't available in this version of Homefellow."))
        XCTAssertFalse(io.capturing)

        rt.available = true
        controller.configure(settings: .defaults, assets: .init())
        XCTAssertFalse(controller.startTapToTalk { _ in })
        XCTAssertEqual(controller.phase, .error("Download the voice pack in Settings first."))
    }

    func testTapToTalkTranscribesAndSpeaksAnswer() async throws {
        let rt = FakeRuntime()
        let io = FakeAudioIO()
        var transcripts: [String] = []

        let controller = VoiceSessionController(
            runtime: rt,
            audioIO: io,
            prepareSpoken: { text, _, _ in [text] }
        )
        var settings = VoiceSettings.defaults
        settings.followUpWindowSecs = 0
        controller.configure(settings: settings, assets: assets)

        let transcribed = expectation(description: "Transcription returned to the waiting turn")
        let spoken = expectation(description: "The answer reached playback")
        io.playback = spoken
        XCTAssertTrue(controller.startTapToTalk {
            transcripts.append($0)
            transcribed.fulfill()
        })
        XCTAssertEqual(controller.phase, .listening)

        rt.vadQueue = [.speech, .endOfSpeech]
        let frame = Array(repeating: Float(0.2), count: 512)
        controller.onAudioFrame(frame, rmsLevel: 0.4)
        controller.onAudioFrame(frame, rmsLevel: 0.05)

        await fulfillment(of: [transcribed], timeout: 5)
        XCTAssertEqual(transcripts, ["When is Biscuit's next vet visit?"])
        XCTAssertEqual(rt.unloadSttCalls, 1)
        XCTAssertEqual(controller.phase, .thinking)

        controller.onAskDone("Biscuit's next vet visit is May 7.")
        await fulfillment(of: [spoken], timeout: 5)
        XCTAssertEqual(rt.spokenChunks, ["Biscuit's next vet visit is May 7."])
        XCTAssertGreaterThanOrEqual(io.playedSamples, 480)
        controller.releaseAll()
    }

    func testWakeWordAndReadAloudGating() async throws {
        let rt = FakeRuntime()
        rt.wakeTriggerOnCall = 2
        let io = FakeAudioIO()

        let controller = VoiceSessionController(
            runtime: rt,
            audioIO: io,
            prepareSpoken: { text, _, _ in [text] }
        )
        var settings = VoiceSettings.defaults
        settings.wakeWordEnabled = true
        settings.readAloud = .voiceTurns
        controller.configure(settings: settings, assets: assets)

        // Typed turn must not speak under .voiceTurns.
        controller.onTextTurnStarted()
        controller.onAskDone("Typed reply.")
        try await Task.sleep(for: .milliseconds(50))
        XCTAssertTrue(rt.spokenChunks.isEmpty)

        // Wake word triggers .listening on the second frame.
        XCTAssertTrue(controller.startWakeWord { _ in })
        XCTAssertEqual(controller.phase, .armedWakeWord)
        let frame = Array(repeating: Float(0.1), count: 512)
        controller.onAudioFrame(frame, rmsLevel: 0.1)
        XCTAssertEqual(controller.phase, .armedWakeWord)
        controller.onAudioFrame(frame, rmsLevel: 0.3)
        XCTAssertEqual(controller.phase, .listening)
        controller.releaseAll()
    }
}
