import SwiftUI
import UIKit

// docs/app.md, "The look", "Colour": the site's palette, light and dark. Every colour on screen is one of these
// or a calendar's own colour. Screens use these names, never a literal.

/// The app's colours, each with its light and dark value.
enum Palette {
    /// All text on the sheet, the selected segment, a ticked check.
    static let ink = dynamic(DesignTokens.ink)
    /// Second lines, dates, where something came from.
    static let ink2 = dynamic(DesignTokens.ink2)
    /// Placeholders only.
    static let ink3 = dynamic(DesignTokens.ink3)
    /// Between rows, under a group's heading.
    static let hairline = dynamic(DesignTokens.hairline)
    /// A column's chosen row (All to-dos, the Address book's households, Settings' sections): the hairline over the
    /// paper, one warm wash whether the row stands on the paper or on a white card (the hairline alone went cool
    /// blue-grey on white).
    static let chosen = dynamic(light: 0xD8D5CE, dark: 0x313652)
    /// The tint of an inline secondary's bordered capsule (`borderedCapsule()`): the system fills the capsule with it
    /// at low strength, a warm tan wash on cream, tan and white (navy's own went a neutral grey that read as
    /// disabled), and a warm slate on navy. Its words are ink.
    static let capsule = person("brown")
    /// The surface everything is read on.
    static let sheet = dynamic(DesignTokens.sheet)
    /// The ground under a grouped list.
    static let paper = dynamic(DesignTokens.paper)
    /// A grouped list's rows, text fields.
    static let row = dynamic(DesignTokens.row)
    /// The one accent.
    @available(*, deprecated, message: "The sun has five uses only: use .buttonStyle(.main), .ringOfLight, .addedFlash or EventRow, or SunUse.<use>.colour.")
    static var sun: Color { sunColour }
    /// The sun itself, reached only through `SunUse` and the design layer's own pieces.
    fileprivate static let sunColour = Color(hex: DesignTokens.sun.light)
    /// The light in the painting's window (the breathing window): the painting's own, not the accent.
    static let windowLight = Color(hex: 0xFFD766)
    /// A just-added flash; Homefellow's own events behind their title.
    static let sunPale = dynamic(DesignTokens.sunPale)
    /// The rule beside Homefellow's own events.
    static let gold = dynamic(DesignTokens.gold)
    /// Words that say something failed, and the words of a button that removes something for good; nothing else.
    static let error = dynamic(DesignTokens.error)
    /// The sky in setup and behind the paintings.
    static let night = Color(hex: DesignTokens.night.light)
    /// Text on a painting or the night sky: the cream, in both modes.
    static let cream = Color(hex: DesignTokens.cream.light)
    /// The ink of the letters on the pastel fills, and on the sun: navy in both modes.
    static let fixedInk = Color(hex: DesignTokens.ink.light)

    /// The six pastel fills behind a letter, in this order: peach, sage, sky, lilac, rose, sand.
    static let fills: [Color] = DesignTokens.fills.map { Color(hex: $0) }

    /// The fill for someone, chosen from their id so it never changes when someone joins.
    static func fill(for id: String) -> Color {
        // FNV-1a over the id's bytes: stable across launches and devices, unlike Swift's own hash.
        var h: UInt32 = 2_166_136_261
        for b in id.utf8 {
            h = (h ^ UInt32(b)) &* 16_777_619
        }
        return fills[Int(h % UInt32(fills.count))]
    }

    /// Each person's and animal's colour, by the core's word (crates/core/src/schema.rs `COLOURS`): theirs
    /// everywhere, on the line beside their events, the ring round their face and their chores. Lighter in dark.
    static func person(_ word: String?) -> Color {
        guard let word, let tone = DesignTokens.people[word] else { return ink3 }
        return dynamic(tone)
    }

    /// A calendar's own colour, as its phone gave it (`#3A7BD5`); ink 2 when it gave none.
    static func calendar(_ hex: String?) -> Color {
        guard let hex, let value = UInt32(hex.trimmingCharacters(in: CharacterSet(charactersIn: "#")), radix: 16) else { return ink2 }
        return Color(hex: value)
    }

    private static func dynamic(_ tone: DesignTokens.Tone) -> Color {
        dynamic(light: tone.light, lightOpacity: tone.lightOpacity, dark: tone.dark, darkOpacity: tone.darkOpacity)
    }

    private static func dynamic(light: UInt32, lightOpacity: Double = 1, dark: UInt32, darkOpacity: Double = 1) -> Color {
        Color(UIColor { traits in
            traits.userInterfaceStyle == .dark ? UIColor(hex: dark, opacity: darkOpacity) : UIColor(hex: light, opacity: lightOpacity)
        })
    }
}

/// The only places the sun may appear ("The sun means 'Homefellow has it'"). Nothing else is yellow: not a
/// selection, a badge, a heading or a link. The design layer gives it only through these: the main button style,
/// the ring of light, the just-added flash, EventRow's Homefellow-own events and chores' stars. A screen that needs the colour
/// itself names its use: `SunUse.mainButton.colour`.
enum SunUse {
    /// The one main button on a screen.
    case mainButton
    /// The ring of light when a face is chosen.
    case ringOfLight
    /// The pale flash on something just added.
    case justAdded
    /// Homefellow's own events: a gold rule and a pale ground behind the title.
    case homefellowEvent
    /// Stars: a chore's, a child's count, a goal's track.
    case stars

    /// The colour for this use: the sun itself for the button and the ring, its pale for the flash and the ground.
    var colour: Color {
        switch self {
        case .mainButton, .ringOfLight, .stars: Palette.sunColour
        case .justAdded, .homefellowEvent: Palette.sunPale
        }
    }
}

extension Color {
    /// A colour from `0xRRGGBB`.
    init(hex: UInt32, opacity: Double = 1) {
        self.init(.sRGB, red: Double((hex >> 16) & 0xFF) / 255, green: Double((hex >> 8) & 0xFF) / 255, blue: Double(hex & 0xFF) / 255, opacity: opacity)
    }
}

extension UIColor {
    /// A colour from `0xRRGGBB`.
    convenience init(hex: UInt32, opacity: Double = 1) {
        self.init(red: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: opacity)
    }
}
