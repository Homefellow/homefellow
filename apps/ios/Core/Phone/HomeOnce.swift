import Observation

/// One save at a time: a second tap while a save is in flight does nothing, so two quick taps make one row.
@MainActor
@Observable
final class HomeOnce {
    /// A save is in flight: buttons that start one are disabled.
    private(set) var busy = false

    /// Runs `work` unless one is already running.
    func run(_ work: @MainActor () async -> Void) async {
        guard !busy else { return }
        busy = true
        defer { busy = false }
        await work()
    }
}
