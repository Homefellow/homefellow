import AppKit
import SwiftUI

// Drawing and colour adapters for the shared Household views.

/// The iPhone's palette, as far as the shared files use it: the six pastels and the faint ink of a drawing's dashes.
enum Palette {
    static var fills: [Color] { MacPalette.fills }
    static var ink3: Color { MacPalette.ink3 }
    static func fill(for id: String) -> Color { MacPalette.fill(for: id) }
}

extension Color {
    /// A colour from `0xRRGGBB` (the iPhone's name for `Color(rgb:)`).
    init(hex: UInt32, opacity: Double = 1) { self.init(rgb: hex, opacity: opacity) }
}

/// A picture as the adding sheet draws it (AddParts.swift): a letter or a symbol on a pastel, a faint symbol, a
/// vehicle's drawing, or the dashed ring before anything is said.
struct AddPicture: View {
    enum Shown: Hashable {
        case letter(String, Pastel), symbol(String, Pastel), wash(String), vehicle(BodyStyle), none
        /// The thing being added, on the colour it will have everywhere: the one its id picks.
        case ownLetter(String, id: String), ownSymbol(String, id: String)
    }

    let shown: Shown
    var side: CGFloat = 60

    var body: some View {
        ZStack {
            switch shown {
            case .letter(let l, let p):
                Circle().fill(p.colour)
                letter(l)
            case .symbol(let s, let p):
                Circle().fill(p.colour)
                symbol(s)
            case .ownLetter(let l, let id):
                Circle().fill(MacPalette.fill(for: id))
                letter(l)
            case .ownSymbol(let s, let id):
                Circle().fill(MacPalette.fill(for: id))
                symbol(s)
            case .wash(let s):
                Circle().fill(MacPalette.ink.opacity(0.06))
                Image(systemName: s).font(.system(size: side * 0.42)).foregroundStyle(MacPalette.ink)
            case .vehicle(let b):
                Circle().fill(MacPalette.fill(for: b.rawValue))
                VehicleArt(style: b, onPastel: true).padding(side * 0.1)
            case .none:
                Circle().strokeBorder(MacPalette.hairline, style: StrokeStyle(lineWidth: 1.5, dash: [4, 4]))
            }
        }
        .frame(width: side, height: side)
        .accessibilityHidden(true)
    }

    private func letter(_ l: String) -> some View {
        Text(l).font(.custom("Onest-SemiBold", size: side * 0.42)).foregroundStyle(MacPalette.fixedInk)
    }

    private func symbol(_ s: String) -> some View {
        Image(systemName: s).font(.system(size: side * 0.42, weight: .medium)).foregroundStyle(MacPalette.fixedInk)
    }
}
