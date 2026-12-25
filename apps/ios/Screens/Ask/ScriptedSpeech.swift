import Foundation

/// Says the words it's given, one at a time, as a recogniser would: each new word a guess first, then settled.
@MainActor
final class ScriptedSpeech: SpeechRecogniser {
    let words: [String]
    let gap: Duration
    var isAvailable = true
    private(set) var startedWith: [String]?
    private(set) var stopped = false
    private(set) var cancelled = false
    private var feeding: Task<Void, Never>?

    init(_ words: [String], gap: Duration = .milliseconds(10)) {
        self.words = words
        self.gap = gap
    }

    func available() async -> Bool { isAvailable }

    func start(vocabulary: [String]) async throws -> AsyncStream<SpeechEvent> {
        startedWith = vocabulary
        let (stream, continuation) = AsyncStream<SpeechEvent>.makeStream()
        let words = words, gap = gap
        feeding = Task {
            defer { continuation.finish() }
            continuation.yield(.words(final: "", guess: ""))
            for i in words.indices {
                try? await Task.sleep(for: gap)
                if Task.isCancelled { break }
                continuation.yield(.level(0.3 + 0.1 * Double(i % 4)))
                continuation.yield(.words(final: words[..<i].joined(separator: " "), guess: words[i]))
            }
            if !Task.isCancelled { continuation.yield(.words(final: words.joined(separator: " "), guess: "")) }
        }
        return stream
    }

    func stop() async {
        stopped = true
        feeding?.cancel()
    }

    func cancel() async {
        cancelled = true
        feeding?.cancel()
    }
}
