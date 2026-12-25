import SwiftUI
import UIKit

// The small pieces Home's screens share: taps that wrap across lines, a choice made with one tap, an appliance's
// kind symbol, a row of a label and a value, and an "add" row. Built from Design/ and the iPhone's own controls.

/// Lays its children out left to right, wrapping to the next line: the taps of a choice.
struct HomeFlowLayout: Layout {
    var spacing: CGFloat = Space.xs

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let width = proposal.width ?? .infinity
        var x: CGFloat = 0, y: CGFloat = 0, line: CGFloat = 0, widest: CGFloat = 0
        for s in subviews {
            let size = s.sizeThatFits(ProposedViewSize(width: width, height: nil))
            if x > 0, x + size.width > width {
                y += line + spacing
                x = 0
                line = 0
            }
            x += size.width + spacing
            line = max(line, size.height)
            widest = max(widest, x - spacing)
        }
        return CGSize(width: min(widest, width), height: y + line)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var x = bounds.minX, y = bounds.minY, line: CGFloat = 0
        for s in subviews {
            let size = s.sizeThatFits(ProposedViewSize(width: bounds.width, height: nil))
            if x > bounds.minX, x + size.width > bounds.maxX {
                y += line + spacing
                x = bounds.minX
                line = 0
            }
            s.place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(width: min(size.width, bounds.width), height: size.height))
            x += size.width + spacing
            line = max(line, size.height)
        }
    }
}

/// One tap of a choice ("Dog", "A grown-up"): bordered in ink; chosen, filled in ink. Never yellow.
struct HomeChoiceTap: View {
    let label: String
    var chosen = false
    /// Briefly filled with sun when it answers one of Home's questions (section 18's moment).
    var answering = false
    let action: () -> Void

    var body: some View {
        Button {
            Haptics.selection()
            action()
        } label: {
            Text(label)
                .font(.onest(16, .medium, follows: .body))
                .multilineTextAlignment(.leading)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, Space.s)
                .padding(.vertical, Space.xs)
                .frame(minHeight: Space.tapTarget)
                .foregroundStyle(answering ? Palette.ink : chosen ? Palette.sheet : Palette.ink)
                // The answer's moment of sun is the "just added" pale: an answer fills in the home.
                .background(Capsule().fill(answering ? SunUse.justAdded.colour : chosen ? Palette.ink : Color.clear))
                .overlay(Capsule().strokeBorder(Palette.ink.opacity(chosen || answering ? 0 : 0.35), lineWidth: 1))
                .contentShape(Capsule())
        }
        .buttonStyle(.padRow)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// A choice as taps that wrap: one tap chooses.
struct HomeChoiceTaps: View {
    let choices: [(id: String, label: String)]
    @Binding var chosen: String?
    /// Tapping the chosen one again leaves nothing chosen.
    var canClear = true
    /// A few choices (a pet's kinds) in one line that scrolls sideways and fades at the card's edge, so none wraps
    /// onto a line of its own. Its row needs no side insets (`HomeChoiceTaps.oneLineInsets`).
    var oneLine = false

    /// The row insets for a one-line row: none at the sides, where the line runs to the card's edge.
    static let oneLineInsets = EdgeInsets(top: Space.xs, leading: 0, bottom: Space.xs, trailing: 0)

    var body: some View {
        if oneLine {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: Space.xs) { taps }
                    .padding(.vertical, Space.xxs)
            }
            .contentMargins(.horizontal, Space.margin, for: .scrollContent)
            .overflowFade()
        } else {
            HomeFlowLayout { taps }
        }
    }

    private var taps: some View {
        ForEach(choices, id: \.id) { c in
            HomeChoiceTap(label: c.label, chosen: chosen == c.id) {
                chosen = (chosen == c.id && canClear) ? nil : c.id
            }
        }
    }
}

/// An appliance's picture on Home: its kind's symbol on a pastel circle chosen from its id.
struct HomeApplianceSymbol: View {
    let kind: String?
    let id: String
    var pictureSize: PictureSize = .row
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let size = pictureSize.side(at: typeSize)
        ZStack {
            Circle().fill(Palette.fill(for: id))
            Image(systemName: Self.symbol(kind))
                .font(.system(size: size * 0.5, weight: .medium))
                .foregroundStyle(Palette.fixedInk)
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    /// The SF Symbol for a kind of appliance.
    static func symbol(_ kind: String?) -> String {
        // The same symbol the adding sheet's tiles show for the kind, so a thing looks the same everywhere.
        guard let kind, kind != "other", let k = ApplianceKinds.all.first(where: { $0.id == kind }) else { return "house" }
        return k.symbol
    }
}

/// A row on a page: a label above or beside its value, both read, the value in ink.
struct HomeDetailLine: View {
    let label: String
    let value: String
    /// What a tap does, as a glyph at the row's end (a phone for a number to call).
    var symbol: String?
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: 2)) : AnyLayout(HStackLayout(alignment: .firstTextBaseline, spacing: Space.s))
        layout {
            Text(label).hfText(.body).foregroundStyle(Palette.ink2)
                // A fixed column, so a long label ("Registration expires") wraps and the values stay in line.
                .frame(width: typeSize.isAccessibilitySize ? nil : 120, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true)
            HStack(spacing: Space.xs) {
                Text(value).hfText(.item).foregroundStyle(Palette.ink)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if let symbol {
                    Image(systemName: symbol).font(.body).foregroundStyle(Palette.ink2).accessibilityHidden(true)
                }
            }
        }
        .frame(minHeight: Space.tapTarget)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

/// The last row of a group: "Add a car or bike", "Add a note", with a plus.
struct HomeAddRow: View {
    let text: String
    var body: some View {
        Label {
            Text(text).hfText(.item).foregroundStyle(Palette.ink)
        } icon: {
            Image(systemName: "plus").foregroundStyle(Palette.ink2)
        }
        // The whole row answers a tap, not only its words.
        .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
        .contentShape(Rectangle())
    }
}

/// A group's heading over its rows, for a List section: Onest SemiBold in ink, sentence case.
struct HomeGroupHeading: View {
    let text: String
    var body: some View {
        Text(text).hfText(.heading).foregroundStyle(Palette.ink).textCase(nil).accessibilityAddTraits(.isHeader)
    }
}
