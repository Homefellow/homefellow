import Foundation

// The Mac coming back to the front: the iPhone catches up each time it becomes active (HomefellowApp's scenePhase),
// so the Mac does too, on NSApplication.didBecomeActive, except around launch, which opening the window already
// covers (startServices calls cameToFront).

@MainActor
enum MacFront {
    /// When the window opened and its first round started; nil before.
    private static var openedAt: Date?
    /// The launch's own activation can arrive just after the window opens: it's the same round.
    static let launchGrace: TimeInterval = 3

    /// The window opened and its services started (the first round is under way).
    static func started(at now: Date = Date()) { openedAt = now }

    /// Whether the app becoming active now should catch up: once the window is open, and not in the moments after it
    /// opened.
    static func cameBack(at now: Date = Date()) -> Bool {
        guard let openedAt else { return false }
        return now.timeIntervalSince(openedAt) > launchGrace
    }

    /// Tests: as if just launched.
    static func reset() { openedAt = nil }
}
