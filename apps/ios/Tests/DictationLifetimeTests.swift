import Foundation
import XCTest
@testable import Homefellow

/// A delayed microphone decision can finish after a new listener has started.
@MainActor
private final class DelayedSpeech: SpeechRecogniser {
    var supported = true
    var pauseFirstStart = false
    var pauseStop = false
    var pendingStart: CheckedContinuation<Void, Never>?
    var pendingStop: CheckedContinuation<Void, Never>?
    var events: AsyncStream<SpeechEvent>.Continuation?
    var stopWords: String?
    var starts = 0

    func available() async -> Bool { supported }

    func start(vocabulary: [String]) async throws -> AsyncStream<SpeechEvent> {
        starts += 1
        if pauseFirstStart && starts == 1 {
            await withCheckedContinuation { pendingStart = $0 }
            throw CancellationError()
        }
        let (stream, events) = AsyncStream<SpeechEvent>.makeStream()
        self.events = events
        events.yield(.words(final: "when is", guess: "lunch"))
        events.yield(.level(0.3))
        return stream
    }

    func stop() async {
        let current = events
        if pauseStop { await withCheckedContinuation { pendingStop = $0 } }
        if let stopWords { current?.yield(.words(final: stopWords, guess: "")) }
        current?.finish()
    }

    func cancel() async { events?.finish() }
}

@MainActor
final class DictationLifetimeTests: XCTestCase {
    private func waitFor(_ ready: () -> Bool, file: StaticString = #filePath, line: UInt = #line) async {
        for _ in 0..<100 where !ready() { try? await Task.sleep(for: .milliseconds(5)) }
        XCTAssertTrue(ready(), file: file, line: line)
    }

    func testClosingWhilePermissionIsPendingCannotResetTheNextDraft() async {
        let r = DelayedSpeech()
        r.pauseFirstStart = true
        let mic = AskDictation(recogniser: r)
        mic.begin(vocabulary: [])
        await waitFor { r.pendingStart != nil }
        await mic.cancel()
        mic.begin(vocabulary: [])
        await waitFor { mic.words == "when is lunch" }
        r.pendingStart?.resume()
        try? await Task.sleep(for: .milliseconds(25))
        XCTAssertEqual(mic.words, "when is lunch")
        await mic.cancel()
        XCTAssertEqual(mic.level, 0)
    }

    func testStopKeepsTheLastSettledWordsForEditing() async {
        let r = DelayedSpeech()
        r.stopWords = "when is dinner"
        let mic = AskDictation(recogniser: r)
        mic.begin(vocabulary: [])
        await waitFor { mic.words == "when is lunch" }
        let result = await mic.stop()
        XCTAssertEqual(result, "When is dinner")
        XCTAssertEqual(mic.state, .idle)
    }

    func testCancelDuringStopDiscardsTheResultAndKeepsTheNextSession() async {
        let r = DelayedSpeech()
        r.pauseStop = true
        let mic = AskDictation(recogniser: r)
        mic.begin(vocabulary: [])
        await waitFor { mic.words == "when is lunch" }
        let stop = Task { await mic.stop() }
        await waitFor { r.pendingStop != nil }
        await mic.cancel()
        mic.begin(vocabulary: [])
        await waitFor { r.starts == 2 && mic.words == "when is lunch" }
        r.pendingStop?.resume()
        let late = await stop.value
        XCTAssertTrue(late.isEmpty)
        XCTAssertEqual(mic.words, "when is lunch")
        await mic.cancel()
    }

    func testUnavailableSpeechCanReturnAndFailureResetsTheMeter() async {
        let r = DelayedSpeech()
        let mic = AskDictation(recogniser: r)
        r.supported = false
        await mic.check()
        XCTAssertFalse(mic.offered)
        r.supported = true
        await mic.check()
        XCTAssertTrue(mic.offered)
        guard mic.offered else { return }
        mic.begin(vocabulary: [])
        await waitFor { mic.level > 0 }
        r.events?.yield(.failed)
        await waitFor { mic.state == .idle }
        XCTAssertEqual(mic.level, 0)
    }

    func testStoppingAListBeforePermissionReturnsLeavesTheNextListenerAlone() async {
        let r = DelayedSpeech()
        r.pauseFirstStart = true
        let listener = ListListener(recogniser: r)
        listener.begin(names: []) { _ in XCTFail("An abandoned list must stay unchanged") }
        await waitFor { r.pendingStart != nil }
        await listener.stop()
        var added: [String] = []
        listener.begin(names: []) { added.append($0) }
        await waitFor { added.count == 1 }
        r.pendingStart?.resume()
        try? await Task.sleep(for: .milliseconds(25))
        XCTAssertTrue(listener.isListening)
        XCTAssertNil(listener.error)
        await listener.stop()
    }
}
