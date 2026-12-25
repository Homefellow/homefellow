import Foundation

// Keeping in step while the app is open (docs/app.md section 21, "Catching up"; docs/sync.md): a round soon after
// coming to the front, then one every 20 seconds or so while the app is in front and belongs, waiting longer each
// time the mailbox doesn't answer (up to five minutes), and none in the background. What a round brings is read
// again and shown without a tap; a round that brings nothing changes nothing on screen.

/// How long to wait before the next round while the app is open.
enum KeepInStepPace {
    /// How active a Family Screen currently is (personal phones stay `.awake` while in front).
    enum ScreenActivity: Equatable, Sendable {
        case awake
        case resting
        case night
    }

    /// The ordinary wait between rounds (kept for backoff tests and legacy callers).
    static let every: Duration = .seconds(20)
    /// Safety-net poll cadence while live WebSocket watch is connected.
    static let watchSafetyEvery: Duration = .seconds(600)
    /// Fallback poll cadence when live watch is unavailable or reconnecting while awake.
    static let fallbackAwakeEvery: Duration = .seconds(60)
    /// Fallback poll cadence on a resting Family Screen when live watch is unavailable.
    static let fallbackRestingEvery: Duration = .seconds(300)
    /// The longest wait, when the mailbox keeps not answering.
    static let longest: Duration = .seconds(300)

    /// The wait after a round: back to the ordinary one when the mailbox answered, doubled when it didn't.
    static func next(after unanswered: Bool, current: Duration) -> Duration {
        unanswered ? min(current * 2, longest) : every
    }

    /// Effective polling interval given live watch connectivity and Family Screen rest state.
    /// Returns `nil` during Family Screen night mode (zero polling; live WS still wakes immediately on poke).
    static func interval(
        base: Duration,
        watchConnected: Bool,
        watchUnsupported: Bool,
        screen: ScreenActivity
    ) -> Duration? {
        if screen == .night { return nil }
        // Preserve short test overrides (e.g. `.milliseconds(60)` in unit tests).
        if base < .seconds(1) { return base }
        if watchConnected { return watchSafetyEvery }
        if screen == .resting { return fallbackRestingEvery }
        if watchUnsupported { return fallbackAwakeEvery }
        return fallbackAwakeEvery
    }
}
