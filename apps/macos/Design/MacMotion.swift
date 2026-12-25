import AppKit
import SwiftUI

// The motion tokens (assets/design/tokens.json, "motion"; docs/app.md, Motion) as SwiftUI animations: the settle
// curve and its timings, and Reduce Motion's 0.2 s fade.

enum MacMotion {
    /// The settle curve, (.3, .7, .2, 1).
    static func settle(_ duration: Double) -> Animation { .timingCurve(0.3, 0.7, 0.2, 1, duration: duration) }

    /// Reduce Motion: the end state reached by a 0.2 s fade.
    static let reduced: Animation = .easeInOut(duration: 0.2)

    /// A done row's strike and dimming: 0.45 s on the settle curve.
    static let doneStrike = 0.45
    /// A row arriving, moving or leaving: the list makes room in 0.5 s.
    static let rowRoom = 0.5

    static func strike(reduceMotion: Bool) -> Animation { reduceMotion ? reduced : settle(doneStrike) }

    /// One layout change (the inspector opening or closing, the board's columns, the sidebar folding): one settled
    /// movement, or with Reduce Motion a 0.2 s cross-fade to where it ends.
    static let layoutDuration = 0.4
    static func layout(reduceMotion: Bool) -> Animation { reduceMotion ? reduced : settle(layoutDuration) }

    /// Reduce Motion, for what isn't a view (the router): the system's setting.
    @MainActor static var reduceMotion: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }
}
