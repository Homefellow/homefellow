import SwiftUI
import UIKit

// docs/app.md, "The look", "Type": Gloock for the one thing a screen is about, Onest for everything read. The
// iPhone's own controls keep the system font. Every style follows Dynamic Type up to the largest sizes.

/// The seven type styles. One Gloock (`display` or `title`) per screen.
enum TypeStyle: CaseIterable {
    /// Gloock 34/38: the day's name on Today, the household's name on Home, a setup question on the sky.
    case display
    /// Gloock 28/32: a page's name, an event's or a to-do's title on its sheet.
    case title
    /// Onest SemiBold 20/26: Home's question, the empty line of a day.
    case lead
    /// Onest SemiBold 15/20: a group's heading ("What needs you").
    case heading
    /// Onest Medium 17/22: a row's title.
    case item
    /// Onest Regular 15/22: a row's second line, a sentence.
    case body
    /// Onest Medium 13/18: names under portraits, times in the week strip.
    case small

    /// The face's PostScript name.
    var face: String {
        switch self {
        case .display, .title: "Gloock-Regular"
        case .lead, .heading: "Onest-SemiBold"
        case .item, .small: "Onest-Medium"
        case .body: "Onest-Regular"
        }
    }

    /// Its size at the default text size.
    var size: CGFloat {
        switch self {
        case .display: 34
        case .title: 28
        case .lead: 20
        case .heading: 15
        case .item: 17
        case .body: 15
        case .small: 13
        }
    }

    /// Its line height at the default text size.
    var lineHeight: CGFloat {
        switch self {
        case .display: 38
        case .title: 32
        case .lead: 26
        case .heading: 20
        case .item: 22
        case .body: 22
        case .small: 18
        }
    }

    /// The system style it scales with.
    var follows: Font.TextStyle {
        switch self {
        case .display: .largeTitle
        case .title: .title
        case .lead: .title3
        case .heading, .body: .subheadline
        case .item: .body
        case .small: .footnote
        }
    }

    var uiFollows: UIFont.TextStyle {
        switch self {
        case .display: .largeTitle
        case .title: .title1
        case .lead: .title3
        case .heading, .body: .subheadline
        case .item: .body
        case .small: .footnote
        }
    }

    /// Whether this is one of the two Gloock styles (at most one per screen).
    var isGloock: Bool { self == .display || self == .title }

    /// The font, scaling with Dynamic Type.
    var font: Font { .custom(face, size: size, relativeTo: follows) }
}

extension Font {
    /// One of the design's type styles.
    static func hf(_ style: TypeStyle) -> Font { style.font }

    /// Onest at a size the design names outside the seven styles (the title field's 22 pt), scaling with `follows`.
    static func onest(_ size: CGFloat, _ weight: OnestWeight = .regular, follows: Font.TextStyle = .body) -> Font {
        .custom(weight.face, size: size, relativeTo: follows)
    }
}

/// Onest's four weights in the app.
enum OnestWeight {
    case regular, medium, semibold, bold
    var face: String {
        switch self {
        case .regular: "Onest-Regular"
        case .medium: "Onest-Medium"
        case .semibold: "Onest-SemiBold"
        case .bold: "Onest-Bold"
        }
    }
}

/// A type style on words: its face and its line height, both scaled with the text size.
struct HFText: ViewModifier {
    let style: TypeStyle
    // Read so the line height is worked out again when the text size changes.
    @Environment(\.dynamicTypeSize) private var typeSize

    func body(content: Content) -> some View {
        let metrics = UIFontMetrics(forTextStyle: style.uiFollows)
        let font = UIFont(name: style.face, size: style.size) ?? .systemFont(ofSize: style.size)
        let scaledFont = metrics.scaledFont(for: font)
        let scaledLine = metrics.scaledValue(for: style.lineHeight)
        content
            .font(style.font)
            // SwiftUI adds this between lines on top of the face's own leading.
            .lineSpacing(max(0, scaledLine - scaledFont.lineHeight))
    }
}

extension View {
    /// Sets one of the design's type styles: `Text("Tuesday").hfText(.display)`.
    func hfText(_ style: TypeStyle) -> some View { modifier(HFText(style: style)) }
    /// Onest's tabular figures, where numbers stand in a column (the agenda's times, a grid's day numbers, a day's
    /// hours, the recovery words' numbers), so "9:00" and "11:00" line up; running text keeps proportional ones.
    func tabularFigures() -> some View { monospacedDigit() }
}
