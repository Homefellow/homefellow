import Foundation
import Observation

// docs/app.md section 23, saying it: the mic beside the field listens on this iPhone only (Ask's own speech, Apple's
// SpeechAnalyzer), and each settled phrase, ended by a pause, is one thing on the list: "peanut butter … dish soap"
// makes two. The words are kept as said, never read for meaning. Nothing is recorded or kept.

@MainActor
@Observable
final class ListListener {
    /// "Listening. Each pause adds one thing.", then what was heard and added.
    private(set) var line = "Listening. Each pause adds one thing."
    private(set) var isListening = false
    private(set) var offered = true
    /// Set when listening fails (mic permission denied, speech unavailable, etc.).
    private(set) var error: String?
    @ObservationIgnored private let recogniser: SpeechRecogniser?
    @ObservationIgnored private var task: Task<Void, Never>?
    @ObservationIgnored private var generation = 0

    init(recogniser: SpeechRecogniser? = nil, onDevice: Bool = true) {
        self.recogniser = recogniser ?? (onDevice ? OnDeviceSpeech() : nil)
        if self.recogniser == nil { offered = false }
        Task { await check() }
    }

    func check() async {
        guard let recogniser, !isListening else { return }
        generation &+= 1
        let id = generation
        let ready = await recogniser.available()
        if id == generation { offered = ready }
    }

    /// Starts listening; each settled phrase goes to `add`, one at a time.
    func begin(names: [String], add: @escaping @MainActor (String) async -> Void) {
        guard let recogniser, offered, !isListening else { return }
        generation &+= 1
        let id = generation
        isListening = true
        error = nil
        line = "Listening. Each pause adds one thing."
        task = Task { [weak self] in
            var taken = ""
            do {
                try Task.checkCancellation()
                let events = try await recogniser.start(vocabulary: names)
                for await event in events {
                    guard let self, self.generation == id, !Task.isCancelled else { return }
                    switch event {
                    case .preparing: self.line = "Getting speech ready…"
                    case .words(let final, let guess):
                        let fresh = ListListener.newPhrase(final: final, taken: taken)
                        if let fresh {
                            taken = final
                            self.line = "Added \(fresh.lowercased()). Say the next thing."
                            await add(fresh)
                        } else if !guess.isEmpty {
                            self.line = "“\(guess)”"
                        }
                    case .level: break
                    case .ended:
                        self.isListening = false
                        return
                    case .failed:
                        self.error = "Couldn't listen right now. Check microphone access in Settings, or type instead."
                        self.isListening = false
                        await recogniser.cancel()
                        return
                    }
                }
            } catch {
                if self?.generation == id && !Task.isCancelled {
                    self?.error = "Couldn't start listening. Check microphone access in Settings, or type instead."
                }
            }
            if self?.generation == id { self?.isListening = false }
        }
    }

    /// Stops listening; a phrase already settled has been added.
    func stop() async {
        guard isListening else { return }
        generation &+= 1
        task?.cancel()
        task = nil
        isListening = false
        await recogniser?.stop()
    }

    /// The phrase settled since what was taken, trimmed and with its first letter capital; nil when nothing new.
    nonisolated static func newPhrase(final: String, taken: String) -> String? {
        guard final.count > taken.count, final.hasPrefix(taken) else { return nil }
        let rest = final.dropFirst(taken.count).trimmingCharacters(in: .whitespacesAndNewlines.union(.punctuationCharacters))
        guard !rest.isEmpty else { return nil }
        return rest.prefix(1).uppercased() + rest.dropFirst()
    }
}
