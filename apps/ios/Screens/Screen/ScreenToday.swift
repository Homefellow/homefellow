import SwiftUI

/// A star and a count, in gold.
struct StarCount: View {
    let count: Int
    var size: CGFloat = 30
    @Environment(\.screenMetrics) private var m

    var body: some View {
        HStack(spacing: m.p(6)) {
            Image(systemName: "star.fill").font(.system(size: m.f(size), weight: .semibold)).foregroundStyle(ScreenInk.star)
                .modifier(EarnedStar(count: count))
            Text("\(count)").font(.screen(size, .bold, m)).foregroundStyle(Palette.ink).contentTransition(.numericText())
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(ScreenWords.stars(count))
    }
}

/// Things laid out in rows, wrapping.
struct ScreenFlow: Layout {
    var spacing: CGFloat = 10

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? .infinity
        var x: CGFloat = 0, y: CGFloat = 0, row: CGFloat = 0, widest: CGFloat = 0
        for v in subviews {
            let s = v.sizeThatFits(.unspecified)
            if x > 0, x + s.width > width { y += row + spacing; x = 0; row = 0 }
            x += s.width + spacing
            widest = max(widest, x - spacing)
            row = max(row, s.height)
        }
        return CGSize(width: min(widest, width), height: y + row)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX, y = bounds.minY, row: CGFloat = 0
        for v in subviews {
            let s = v.sizeThatFits(.unspecified)
            if x > bounds.minX, x + s.width > bounds.maxX { y += row + spacing; x = bounds.minX; row = 0 }
            v.place(at: CGPoint(x: x, y: y), proposal: .unspecified)
            x += s.width + spacing
            row = max(row, s.height)
        }
    }
}
