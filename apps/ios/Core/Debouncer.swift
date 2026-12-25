import Foundation

/// Runs an action once things have settled: each `poke` restarts the wait, so a burst of pokes makes one run.
@MainActor
final class Debouncer {
    private let settle: Duration
    private var pending: Task<Void, Never>?

    init(settle: Duration) { self.settle = settle }

    /// Asks for `action` once `settle` has passed with no other poke.
    func poke(_ action: @escaping @MainActor () async -> Void) {
        pending?.cancel()
        pending = Task { [settle] in
            try? await Task.sleep(for: settle)
            guard !Task.isCancelled else { return }
            await action()
        }
    }
}
