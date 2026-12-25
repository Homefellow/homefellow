import SwiftUI

// The window and the system size class choose how much fits in the content area. The shell
// independently chooses its navigation edge from the window's proportions.

enum WidthTier: Comparable {
    case compact, medium, wide

    /// Where medium starts.
    static let mediumFrom: CGFloat = 600
    /// Where wide starts.
    static let wideFrom: CGFloat = 1100

    /// The tier of a window (or a content area) this wide. Checked in Tests/WidthTierTests.swift.
    static func of(width: CGFloat) -> WidthTier {
        if width >= wideFrom { return .wide }
        if width >= mediumFrom { return .medium }
        return .compact
    }

    /// The tier for the system's horizontal size class and the window's width: a compact size class is always the
    /// phone's layout, whatever the width says (an iPhone in landscape is wider than 600 pt).
    static func of(sizeClass: UserInterfaceSizeClass?, width: CGFloat) -> WidthTier {
        guard sizeClass == .regular else { return .compact }
        return max(.medium, of(width: width))
    }

    /// How many panels sit side by side on a board (Today's) this wide: one on the phone's width, two from 600,
    /// and the agenda's own column beside them from 1100.
    static func boardColumns(width: CGFloat) -> Int {
        switch of(width: width) {
        case .compact: 1
        case .medium: 2
        case .wide: 3
        }
    }
}

extension EnvironmentValues {
    /// The window's width tier, set once at the shell (MainTabs) from the window's own width.
    @Entry var widthTier: WidthTier = .compact
}
