import Foundation
import Observation

/// What a recogniser reports.
enum SpeechEvent: Equatable, Sendable {
    /// Getting Apple's speech model onto the phone (once), with how far, when known.
    case preparing(Double?)
    /// Listening: the words settled so far, and the quick guess at what follows.
    case words(final: String, guess: String)
    /// How loud, 0 to 1, for the small meter.
    case level(Double)
    /// It stopped by itself.
    case ended
    /// It couldn't go on.
    case failed
}

/// Something that turns speech into words on this device.
@MainActor
protocol SpeechRecogniser: AnyObject {
    /// Whether it can work here, on the phone alone.
    func available() async -> Bool
    /// Starts listening, with the names it should know; its events come on the stream until it ends.
    func start(vocabulary: [String]) async throws -> AsyncStream<SpeechEvent>
    /// Stop input and close the stream after the last words. A caller can
    /// then drain the settled words before it returns them for editing.
    func stop() async
    /// Stops at once, keeping nothing.
    func cancel() async
}

/// The mic's state, for the question box.
@MainActor
@Observable
final class AskDictation {
    enum State: Equatable {
        /// No speech on this device alone: no mic.
        case unavailable
        case idle
        /// "Getting speech ready…", with how far when known.
        case preparing(Double?)
        /// The words so far: settled, and the quick guess.
        case listening(final: String, guess: String)
    }

    private(set) var state: State = .idle
    private(set) var level: Double = 0
    @ObservationIgnored private let recogniser: SpeechRecogniser?
    @ObservationIgnored private var listening: Task<Void, Never>?
    @ObservationIgnored private var generation = 0
    @ObservationIgnored private var stopping = false

    init(recogniser: SpeechRecogniser?) {
        self.recogniser = recogniser
        if recogniser == nil { state = .unavailable }
    }

    /// Whether the mic is shown.
    var offered: Bool { state != .unavailable }
    var isListening: Bool {
        switch state {
        case .listening, .preparing: true
        default: false
        }
    }

    /// The words so far, as one: what Stop leaves in the field.
    var words: String {
        guard case .listening(let final, let guess) = state else { return "" }
        return [final, guess].filter { !$0.isEmpty }.joined(separator: final.isEmpty || guess.isEmpty ? "" : " ")
    }

    /// Support can change with the language, the installed assets or a
    /// return from Settings. A late check cannot interrupt a new recording.
    func check() async {
        guard let recogniser, !isListening else { return }
        generation &+= 1
        let id = generation
        let ready = await recogniser.available()
        if id == generation { state = ready ? .idle : .unavailable }
    }

    func begin(vocabulary: [String]) {
        guard let recogniser, state == .idle else { return }
        generation &+= 1
        let id = generation
        state = .preparing(nil)
        listening = Task { [weak self] in
            do {
                try Task.checkCancellation()
                let events = try await recogniser.start(vocabulary: vocabulary)
                for await event in events {
                    guard let self, self.generation == id, !Task.isCancelled else { return }
                    switch event {
                    case .preparing(let p): self.state = .preparing(p)
                    case .words(let final, let guess): self.state = .listening(final: final, guess: guess)
                    case .level(let l): self.level = l
                    case .ended: self.level = 0; return
                    case .failed:
                        await self.cancel()
                        return
                    }
                }
            } catch {
                guard let self, self.generation == id else { return }
                self.reset()
            }
        }
    }

    /// Stop keeps the final words for editing. A later Cancel wins even if
    /// the recogniser is still finishing its last phrase.
    func stop() async -> String {
        guard let listening, !stopping else { return "" }
        if case .preparing = state { await cancel(); return "" }
        stopping = true
        let id = generation
        await recogniser?.stop()
        await listening.value
        guard id == generation else { return "" }
        let said = words
        reset()
        return Self.tidy(said)
    }

    func cancel() async {
        guard listening != nil else { return }
        reset()
        await recogniser?.cancel()
    }

    private func reset() {
        generation &+= 1
        listening?.cancel()
        listening = nil
        stopping = false
        level = 0
        if state != .unavailable { state = .idle }
    }

    /// The words as they'll sit in the field: trimmed, the first letter capital. Nothing else is changed.
    nonisolated static func tidy(_ s: String) -> String {
        let t = s.trimmingCharacters(in: .whitespacesAndNewlines)
        return t.prefix(1).uppercased() + t.dropFirst()
    }

    /// Where the words go: after anything already typed.
    nonisolated static func appended(_ words: String, to draft: String) -> String {
        guard !words.isEmpty else { return draft }
        return draft.isEmpty ? words : draft + " " + words
    }
}
