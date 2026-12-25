import AppKit
import SwiftUI

// docs/app.md, "The look", "Colour": the same palette as the iPhone's (apps/ios/Design/Palette.swift), light and
// dark, from assets/design/tokens.json. scripts/check-contracts.sh fails when a value here differs from that file.

enum MacPalette {
    /// All text on the sheet.
    static let ink = adaptive(DesignTokens.ink)
    /// Second lines, dates, where something came from.
    static let ink2 = adaptive(DesignTokens.ink2)
    /// Placeholders.
    static let ink3 = adaptive(DesignTokens.ink3)
    /// Between rows, under a group's heading.
    static let hairline = adaptive(DesignTokens.hairline)
    /// The surface everything is read on.
    static let sheet = adaptive(DesignTokens.sheet)
    /// The ground under a list, the sidebar.
    static let paper = adaptive(DesignTokens.paper)
    /// A list's rows, text fields.
    static let row = adaptive(DesignTokens.row)
    /// The one accent ("Homefellow has it"): the main button, the ring of light, stars.
    static let sun = Color(rgb: DesignTokens.sun.light)
    /// A just-added flash; Homefellow's own events behind their title.
    static let sunPale = adaptive(DesignTokens.sunPale)
    /// The rule beside Homefellow's own events.
    static let gold = adaptive(DesignTokens.gold)
    /// Words that say something failed.
    static let error = adaptive(DesignTokens.error)
    /// The sky in setup and behind the paintings.
    static let night = Color(rgb: DesignTokens.night.light)
    /// Text on a painting or the night sky: the cream, in both modes.
    static let cream = Color(rgb: DesignTokens.cream.light)
    /// The ink of the letters on the pastel fills, and on the sun: navy in both modes.
    static let fixedInk = Color(rgb: DesignTokens.ink.light)

    /// A glyph or a label drawn as a control (an inspector's or a menu's symbol, a borderless button's words): the
    /// ink, navy on the cream and cream on the navy, never the system's blue and never navy on navy.
    static let controlTint = adaptive(light: 0x1A2150, dark: 0xFFF6E5)
    /// The tint the system's own controls take, app-wide: what a switch, a ticked box, a chosen radio or segment is
    /// filled with. The ink's navy on the cream; on the navy a lifted slate navy, light enough to carry the white knob
    /// and tick (cream would lose them) and to read as a glyph.
    static let controlOn = adaptive(light: 0x1A2150, dark: 0x7783B4)
    /// A panel on a board (Today, Home): the paper on the cream; on the navy, the row's lifted navy, so each panel
    /// reads as a surface of its own on the sheet.
    static let panel = adaptive(light: 0xF5F0E4, dark: 0x1C2A4A)
    /// A chosen row (the sidebar's place, a column's household, an open row on a board): an ink wash.
    static let selection = adaptive(light: 0x14203A, lightOpacity: 0.09, dark: 0xFFF6E5, darkOpacity: 0.12)

    /// The six pastel fills behind a letter, in this order: peach, sage, sky, lilac, rose, sand.
    static let fills: [Color] = DesignTokens.fills.map { Color(rgb: $0) }

    /// The fill for someone, chosen from their id so it never changes when someone joins: the same FNV-1a hash
    /// as the iPhone's (apps/ios/Design/Palette.swift), so a person has the same fill on every device.
    static func fill(for id: String) -> Color {
        var h: UInt32 = 2_166_136_261
        for b in id.utf8 {
            h = (h ^ UInt32(b)) &* 16_777_619
        }
        return fills[Int(h % UInt32(fills.count))]
    }

    /// Each person's and animal's colour, by the core's word (`teal`, `violet`, `orange`, …): theirs everywhere,
    /// on the rule beside their events, the ring round a child's face and their ticked chores. Lighter in dark;
    /// ink 3 when they have none.
    static func person(_ name: String?) -> Color {
        guard let word = name?.lowercased(), let tone = DesignTokens.people[word] else { return ink3 }
        return adaptive(tone)
    }

    /// A calendar's own colour, as its device gave it (`#3A7BD5`); ink 2 when it gave none.
    static func calendar(_ hex: String?) -> Color {
        guard let hex else { return ink2 }
        let cleaned = hex.trimmingCharacters(in: CharacterSet(charactersIn: "# "))
        guard cleaned.count == 6, let value = UInt32(cleaned, radix: 16) else { return ink2 }
        return Color(rgb: value)
    }

    private static func adaptive(_ tone: DesignTokens.Tone) -> Color {
        adaptive(light: tone.light, lightOpacity: tone.lightOpacity, dark: tone.dark, darkOpacity: tone.darkOpacity)
    }

    private static func adaptive(light: UInt32, lightOpacity: Double = 1, dark: UInt32, darkOpacity: Double = 1) -> Color {
        Color(nsColor: NSColor(name: nil) { appearance in
            let isDark = appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
            return NSColor(rgb: isDark ? dark : light, alpha: CGFloat(isDark ? darkOpacity : lightOpacity))
        })
    }
}

extension Color {
    init(rgb: UInt32, opacity: Double = 1) {
        self.init(
            red: Double((rgb >> 16) & 0xFF) / 255.0,
            green: Double((rgb >> 8) & 0xFF) / 255.0,
            blue: Double(rgb & 0xFF) / 255.0,
            opacity: opacity
        )
    }
}

extension NSColor {
    convenience init(rgb: UInt32, alpha: CGFloat = 1) {
        self.init(
            srgbRed: CGFloat((rgb >> 16) & 0xFF) / 255.0,
            green: CGFloat((rgb >> 8) & 0xFF) / 255.0,
            blue: CGFloat(rgb & 0xFF) / 255.0,
            alpha: alpha
        )
    }
}
