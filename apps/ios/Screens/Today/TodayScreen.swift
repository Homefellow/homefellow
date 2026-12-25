import SwiftUI

/// The three views of the calendar.
enum TodayView: String, CaseIterable, Identifiable {
    case agenda = "Agenda", week = "Week", month = "Month"
    var id: String { rawValue }
}

/// Choosing Agenda, Week or Month: the new view crossfades in place while the switch's selection slides, both
/// finishing together; a crossfade is what Reduce Motion keeps too, at its 0.2 s.
enum TodayViewSwitch {
    static let fade = Animation.easeInOut(duration: 0.25)
}

extension View {
    /// A row of Today's plain list: clear over the sheet drawn behind, the design's side margins, hairlines between.
    func plainRow(insets: EdgeInsets = EdgeInsets(top: 0, leading: Space.margin, bottom: 0, trailing: Space.margin), separator: Bool = true) -> some View {
        listRowInsets(insets)
            .listRowBackground(Color.clear)
            .listRowSeparator(separator ? .visible : .hidden, edges: .bottom)
            // Never a rule over a list's first row, with nothing above it.
            .listRowSeparator(.hidden, edges: .top)
            .listRowSeparatorTint(Palette.hairline)
    }
}

/// An agenda row's rule starts on the rows' title edge (past the rule and time columns), the same under an event as
/// under a to-do, never under the time.
struct AgendaTitleRule: ViewModifier {
    @Environment(\.horizontalSizeClass) private var sizeClass
    @ScaledMetric(relativeTo: .subheadline) private var compactTime: CGFloat = AgendaGrid.compactTime
    @ScaledMetric(relativeTo: .subheadline) private var regularTime: CGFloat = AgendaGrid.regularTime

    func body(content: Content) -> some View {
        let time = sizeClass == .regular ? regularTime : compactTime
        content.alignmentGuide(.listRowSeparatorLeading) { d in d[.leading] + AgendaGrid.checkColumn(time: time) + Space.xs }
    }
}

/// An add row among an agenda's rows: + where a to-do's check sits, the words on the title edge.
struct AgendaAddLabel: View {
    let text: String
    @Environment(\.horizontalSizeClass) private var sizeClass
    @ScaledMetric(relativeTo: .subheadline) private var compactTime: CGFloat = AgendaGrid.compactTime
    @ScaledMetric(relativeTo: .subheadline) private var regularTime: CGFloat = AgendaGrid.regularTime

    var body: some View {
        HStack(spacing: Space.xs) {
            Image(systemName: "plus").font(.body.weight(.medium))
                .frame(width: Space.tapTarget)
                .frame(width: AgendaGrid.checkColumn(time: sizeClass == .regular ? regularTime : compactTime), alignment: .leading)
                .accessibilityHidden(true)
            Text(text).hfText(.item)
        }
        .foregroundStyle(Palette.ink)
        .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
        .contentShape(Rectangle())
    }
}

extension NeedsYou {
    /// What needs you, with a to-do just added kept in sight: where the rows are full it takes the last one (the
    /// one it displaces goes into "more"), so its added flash plays where the person can see it (iphone-003).
    static func pick(_ list: [DueTodo], keeping id: RowID?) -> (rows: [DueTodo], more: Int) {
        let picked = pick(list)
        guard let id, !picked.rows.contains(where: { $0.id == id }), !picked.rows.isEmpty,
              let added = list.first(where: { $0.id == id && $0.open && !$0.done && $0.stopped == nil }) else { return picked }
        return (Array(picked.rows.dropLast()) + [added], picked.more)
    }
}
