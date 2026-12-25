import SwiftUI

// The family screen's look: the app's palette and type, sized to be read from across a kitchen. It is drawn for
// an iPad Pro 13" turned sideways (1376 by 1032 points) and scaled from there: an 11" iPad's spacing shrinks with
// its size, its words less, so a title is never smaller than 25 points. Sizes don't follow Dynamic Type: the
// screen is read from two or three metres by everyone in the house, not held by one person.

struct ScreenMetrics: Equatable {
    let size: CGSize

    var portrait: Bool { size.height > size.width }
    /// Shorter than the 13" turned sideways: the 11" turned sideways, and narrow windows.
    var short: Bool { !portrait && size.height < 960 }

    /// The layout's scale against the 13" iPad turned the same way.
    var s: CGFloat {
        let base = portrait ? CGSize(width: 1032, height: 1376) : CGSize(width: 1376, height: 1032)
        return min(1.2, max(0.55, min(size.width / base.width, size.height / base.height)))
    }

    /// The words' scale: less than the layout's on a smaller screen, so they stay readable from the sink.
    var t: CGFloat { min(1.15, max(0.9, s)) }

    /// A length from the design (13" sideways) at this size.
    func p(_ v: CGFloat) -> CGFloat { (v * s).rounded() }
    /// A type size from the design at this size.
    func f(_ v: CGFloat) -> CGFloat { (v * t).rounded() }

    /// The margin at each side.
    var margin: CGFloat { p(portrait ? 36 : 44) }
    /// Only the toast overlays the dock. The places get the remaining space directly.
    var navRoom: CGFloat { portrait ? 88 : 0 }
}

extension EnvironmentValues {
    @Entry var screenMetrics = ScreenMetrics(size: CGSize(width: 1376, height: 1032))
}

extension Font {
    /// Onest at a design size, scaled for this screen.
    static func screen(_ size: CGFloat, _ weight: OnestWeight = .medium, _ m: ScreenMetrics) -> Font {
        .custom(weight.face, fixedSize: m.f(size))
    }

    /// Gloock at a design size: the one thing a view is about (the day, a sheet's heading).
    static func screenDisplay(_ size: CGFloat, _ m: ScreenMetrics) -> Font {
        .custom("Gloock-Regular", fixedSize: m.f(size))
    }
}

/// The screen's own colours: the app's palette, with each person's colour (ScreenData's `PersonColour`).
enum ScreenInk {
    /// Words on the painting and the night: the cream.
    static let cream = Palette.cream
    /// A star: gold, as Homefellow's own events' rule.
    static let star = Palette.gold
    /// An empty star still to earn.
    static let starToEarn = Palette.hairline
    /// The night: almost black, with a warm dim clock.
    static let nightGround = Color.black
    static let nightWords = Color(red: 1, green: 214 / 255, blue: 160 / 255).opacity(0.32)
}

/// A person's round face, any size, in their colour's ring when `ringed`.
struct ScreenFace: View {
    let person: ScreenPerson?
    let side: CGFloat
    var ringed = false
    /// Nil: added on the screen itself (its own symbol).
    var screenItself = false

    var body: some View {
        Group {
            if let person {
                PictureView(picture: person.picture, name: person.name, id: person.id, fixedSide: side)
            } else {
                Image(systemName: "rectangle.on.rectangle")
                    .font(.system(size: side * 0.42, weight: .medium))
                    .foregroundStyle(Palette.ink2)
                    .frame(width: side, height: side)
                    .background(Circle().fill(Palette.hairline.opacity(0.5)))
                    .accessibilityLabel("This screen")
            }
        }
        .padding(ringed ? side * 0.045 : 0)
        .background {
            if ringed, let person {
                Circle().fill(Palette.sheet)
                Circle().strokeBorder(person.colour.colour, lineWidth: max(3, side * 0.055))
            }
        }
    }
}

/// The rule beside an event: the colour of each person it's for, stacked; striped for busy; all the family's
/// colours for an event for everyone; ink 3 for nobody's.
struct ScreenRule: View {
    let colours: [Color]
    var busy = false
    var width: CGFloat = 8

    var body: some View {
        Group {
            if busy, let c = colours.first {
                Capsule().strokeBorder(c, lineWidth: 1.5)
                    .background(Stripes(colour: c).clipShape(Capsule()))
            } else if colours.isEmpty {
                Capsule().fill(Palette.ink3)
            } else {
                VStack(spacing: 0) { ForEach(colours.indices, id: \.self) { colours[$0] } }.clipShape(Capsule())
            }
        }
        .frame(width: width)
        .accessibilityHidden(true)
    }

    private struct Stripes: View {
        let colour: Color
        var body: some View {
            Canvas { ctx, size in
                var x = -size.height
                while x < size.width + size.height {
                    var p = Path()
                    p.move(to: CGPoint(x: x, y: size.height))
                    p.addLine(to: CGPoint(x: x + size.height, y: 0))
                    ctx.stroke(p, with: .color(colour), lineWidth: 2.5)
                    x += 7
                }
            }
        }
    }
}

/// A big round check, ink when done.
struct ScreenCheck: View {
    let done: Bool
    let side: CGFloat

    var body: some View {
        ZStack {
            Circle().strokeBorder(Palette.ink.opacity(0.24), lineWidth: 2.5).opacity(done ? 0 : 1)
            Circle().fill(Palette.ink).opacity(done ? 1 : 0)
            Image(systemName: "checkmark")
                .font(.system(size: side * 0.42, weight: .bold))
                .foregroundStyle(Palette.sheet)
                .scaleEffect(done ? 1 : 0.6)
                .opacity(done ? 1 : 0)
        }
        .frame(width: side, height: side)
        .animation(.easeOut(duration: 0.25), value: done)
    }
}

/// A capsule button on the screen, at least 64 points tall: plain (an ink hairline) or the one main button (sun).
struct ScreenButtonStyle: ButtonStyle {
    var main = false
    var round = false
    @Environment(\.screenMetrics) private var m

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.screen(23, .semibold, m))
            .foregroundStyle(main ? Palette.fixedInk : Palette.ink)
            .padding(.horizontal, round ? 0 : m.p(26))
            .frame(minWidth: round ? m.p(64) : nil, minHeight: m.p(64))
            .background {
                if main {
                    Capsule().fill(SunUse.mainButton.colour)
                        .shadow(color: Palette.gold.opacity(0.25), radius: 11, y: 8)
                } else {
                    Capsule().strokeBorder(Palette.ink.opacity(0.24), lineWidth: 2)
                }
            }
            .contentShape(Capsule())
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
    }
}

extension ButtonStyle where Self == ScreenButtonStyle {
    static var screen: ScreenButtonStyle { ScreenButtonStyle() }
    static var screenMain: ScreenButtonStyle { ScreenButtonStyle(main: true) }
    static var screenRound: ScreenButtonStyle { ScreenButtonStyle(round: true) }
}

/// A heading over a column: words and a quiet count, over a hairline.
struct ScreenColumnHeading: View {
    let title: String
    var trailing: String?
    @Environment(\.screenMetrics) private var m

    var body: some View {
        VStack(spacing: m.p(12)) {
            HStack(alignment: .firstTextBaseline) {
                Text(title).font(.screen(25, .semibold, m)).foregroundStyle(Palette.ink)
                Spacer(minLength: 8)
                if let trailing { Text(trailing).font(.screen(20, .medium, m)).foregroundStyle(Palette.ink2) }
            }
            Rectangle().fill(Palette.hairline).frame(height: 2)
        }
        .padding(.bottom, m.p(6))
        .accessibilityAddTraits(.isHeader)
    }
}

enum ScreenWords {
    /// "7:42", the clock as the screen shows it (no am or pm: it's on the wall).
    static func clock(_ date: Date, zone: TimeZone) -> String {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = zone
        let h = c.component(.hour, from: date), m = c.component(.minute, from: date)
        return "\(h % 12 == 0 ? 12 : h % 12):" + String(format: "%02d", m)
    }

    /// "9 am", "4:30 pm"; `half: false` leaves off am and pm.
    static func time(_ m: DayMinute, half: Bool = true) -> String {
        let h = m.minutes / 60, mm = m.minutes % 60
        let t = mm == 0 ? "\(h % 12 == 0 ? 12 : h % 12)" : "\(h % 12 == 0 ? 12 : h % 12):" + String(format: "%02d", mm)
        return half ? t + (h < 12 ? " am" : " pm") : t
    }

    /// "Sam", "Sam and Jo", "Sam, Jo and Eli", "Everyone" for the whole family.
    static func who(_ ids: [RowID], in s: ScreenSnapshot) -> String {
        let people = s.people.filter { $0.kind != .animal }
        if ids.count >= 2, people.count >= 3, people.allSatisfy({ ids.contains($0.id) }) { return "Everyone" }
        let names = ids.compactMap { s.person($0)?.name }
        switch names.count {
        case 0: return ""
        case 1: return names[0]
        default: return names.dropLast().joined(separator: ", ") + " and " + names.last!
        }
    }

    /// Whether an event is for the whole family (its rule then runs through everyone's colours).
    static func isEveryone(_ ids: [RowID], in s: ScreenSnapshot) -> Bool {
        let people = s.people.filter { $0.kind != .animal }
        return people.count >= 3 && people.allSatisfy { ids.contains($0.id) }
    }

    /// A busy-only calendar's time: "Sam is busy", or "Busy" for a calendar that's nobody's in particular.
    static func busy(_ id: RowID, in s: ScreenSnapshot) -> String {
        s.person(id).map { "\($0.name) is busy" } ?? "Busy"
    }

    /// Why something couldn't be done, in the core's words for the screen.
    static func refusal(_ error: Error) -> String {
        if let r = error as? CoreRefusal {
            switch r.code {
            case .notOnAScreen: return "That needs a phone."
            case .tooLateToUndo: return "Too late to undo here. A grown-up can, with the code."
            default: return r.words(for: .saving) ?? "That didn't work. Try again."
            }
        }
        return "That didn't work. Try again."
    }

    /// "1 star", "2 stars".
    static func stars(_ n: Int) -> String { n == 1 ? "1 star" : "\(n) stars" }
}
