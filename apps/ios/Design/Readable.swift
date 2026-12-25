import SwiftUI

// On a wide screen (an iPad, or a wide window of one) lines are kept a readable width: the paintings and the
// sheet still run edge to edge, and what's read sits in a column in the middle, as wide as the widest iPhone's
// lines and a little more. On an iPhone nothing changes: its screen is narrower than the column.

enum Readable {
    /// The column's width, its own 20 pt margins included.
    static let widest: CGFloat = 720

    /// How far in from each side what's read starts, in a frame `width` wide: the design's 20 pt margin on an
    /// iPhone, more on an iPad so the column is `widest` across, centred.
    static func side(width: CGFloat) -> CGFloat { max(Space.margin, (width - widest) / 2) }

    /// The room a scroll view adds at each side, outside its rows' own 20 pt insets.
    static func extra(width: CGFloat) -> CGFloat { side(width: width) - Space.margin }
}

extension EnvironmentValues {
    /// The room `readableColumn()` adds at each side of what scrolls (0 on an iPhone), for a view inside it that
    /// lines itself up with the frame's edge rather than the column's (the day's name on Today's painting).
    @Entry var readableExtra: CGFloat = 0
}

/// What scrolls in this view keeps its lines a readable width (MainTabs puts it on each tab's stack). A view that
/// scrolls sideways inside sets its own margins and isn't touched.
struct ReadableColumn: ViewModifier {
    @State private var width: CGFloat = 0

    func body(content: Content) -> some View {
        let extra = Readable.extra(width: width)
        content
            .contentMargins(.horizontal, extra, for: .scrollContent)
            .environment(\.readableExtra, extra)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }
}

/// An inset grouped list's column: its groups inset, rounded, on the design's 20 pt margin (more on a wide screen,
/// to keep the lines a readable width). A grouped list draws its inset from its content margins: at 0 its groups ran
/// edge to edge as square bands. A section that runs edge to edge on purpose (Home's painting) sets its own
/// section margins.
struct GroupedColumn: ViewModifier {
    @State private var width: CGFloat = 0
    @Environment(\.inWideSettings) private var inWideSettings

    func body(content: Content) -> some View {
        // A Settings page from medium up keeps its groups on its Gloock title's edge (WideSettingsColumn), as every
        // other Settings page does, not centred.
        let leading = inWideSettings ? WideSettingsLayout.pageMargin : Readable.side(width: width)
        let trailing = inWideSettings ? WideSettingsLayout.trailing(width: width) : Readable.side(width: width)
        content
            .contentMargins(.leading, leading, for: .scrollContent)
            .contentMargins(.trailing, trailing, for: .scrollContent)
            .environment(\.readableExtra, Readable.extra(width: width))
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }
}

/// The design's side margins, widened on a wide screen to keep the column a readable width.
struct SideMargins: ViewModifier {
    @State private var width: CGFloat = 0

    func body(content: Content) -> some View {
        content
            .padding(.horizontal, Readable.side(width: width))
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
    }
}

extension View {
    /// What scrolls in this view keeps its lines a readable width on a wide screen.
    func readableColumn() -> some View { modifier(ReadableColumn()) }

    /// One pane of a two-pane screen (the address book, Photos, Lists on an iPad): its lines are laid out in the
    /// pane's own width, not the whole window's. Without it the tab's readable column, measured on the window, adds
    /// its margins inside a 320 pt pane too and squeezes the list to nothing. A narrow pane gets the design's 20 pt
    /// margins; a wide one is kept a readable width in its own middle.
    func pane() -> some View { modifier(ReadableColumn()) }
}
