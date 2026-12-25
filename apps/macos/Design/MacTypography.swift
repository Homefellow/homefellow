import AppKit
import SwiftUI

// docs/app.md, "The look", "Type" and "Surfaces", as the Mac draws them: the seven type styles under the guide's
// names (each with one desktop size), the one space scale, groups of rows under a heading, and the two buttons.

/// The one scale of space: 4, 8, 12, 16, 24, 32, 48, 64 pt, nothing between.
enum MacSpace {
    static let xxs: CGFloat = 4
    static let xs: CGFloat = 8
    static let s: CGFloat = 12
    static let m: CGFloat = 16
    static let l: CGFloat = 24
    static let xl: CGFloat = 32
    static let xxl: CGFloat = 48
    static let xxxl: CGFloat = 64
}

/// The seven type styles, under the guide's names. The faces are the iPhone's; the sizes are a desktop's, one
/// each. One Gloock (`display` or `title`) per screen.
enum MacTypeStyle: CaseIterable {
    /// Gloock: the day's name on Today, a page's name, the first screen's "Homefellow".
    case display
    /// Gloock: a place's name in its bar, a sheet's heading.
    case title
    /// Onest SemiBold: Home's question, the empty line of a day.
    case lead
    /// Onest SemiBold: a group's heading ("What needs you").
    case heading
    /// Onest Medium: a row's title.
    case item
    /// Onest Regular: a row's second line, a sentence.
    case body
    /// Onest Medium: names under pictures, times, a field's label.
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

    /// Its size on a Mac at the default text size.
    var size: CGFloat {
        switch self {
        case .display: 26
        case .title: 22
        case .lead: 15
        case .heading: 13
        case .item: 13
        case .body: 13
        case .small: 11
        }
    }

    /// Its line height at the default text size.
    var lineHeight: CGFloat {
        switch self {
        case .display: 32
        case .title: 26
        case .lead: 20
        case .heading: 18
        case .item: 18
        case .body: 18
        case .small: 14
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

    /// The font, scaling with the system's text size where macOS gives one.
    var font: Font { .custom(face, size: size, relativeTo: follows) }

    /// What SwiftUI must add between lines, on top of the face's own, to reach the style's line height.
    var extraLeading: CGFloat { Self.extraLeadings[self] ?? 0 }

    /// Worked out once from each face's own metrics.
    private static let extraLeadings: [MacTypeStyle: CGFloat] = Dictionary(uniqueKeysWithValues: allCases.map { style in
        guard let font = NSFont(name: style.face, size: style.size) else { return (style, 0) }
        return (style, max(0, style.lineHeight - (font.ascender - font.descender + font.leading)))
    })
}

extension Font {
    /// One of the design's type styles, where only a font is wanted (a symbol beside words, a text field).
    static func mac(_ style: MacTypeStyle) -> Font { style.font }
}

/// A type style on words: its face and its line height, both scaled with the text size.
struct MacText: ViewModifier {
    let style: MacTypeStyle
    @ScaledMetric private var scale: CGFloat = 1

    init(style: MacTypeStyle) {
        self.style = style
        _scale = ScaledMetric(wrappedValue: 1, relativeTo: style.follows)
    }

    func body(content: Content) -> some View {
        content
            .font(style.font)
            .lineSpacing(style.extraLeading * scale)
    }
}

extension View {
    /// Sets one of the design's type styles: `Text("Sunday").macText(.display)`.
    func macText(_ style: MacTypeStyle) -> some View { modifier(MacText(style: style)) }
}

/// A hairline: between rows, under a group's heading.
struct MacHairline: View {
    /// One device pixel thick: half a point on a Retina screen, a point on a standard one.
    @Environment(\.displayScale) private var displayScale

    var body: some View {
        Rectangle().fill(MacPalette.hairline).frame(height: 1 / max(displayScale, 1)).accessibilityHidden(true)
    }
}

/// A hairline standing upright: between columns, and a calendar's days. One device pixel wide, as MacHairline.
struct MacVerticalHairline: View {
    @Environment(\.displayScale) private var displayScale

    var body: some View {
        Rectangle().fill(MacPalette.hairline).frame(width: 1 / max(displayScale, 1)).accessibilityHidden(true)
    }
}

/// A group: a heading over a hairline, with its rows beneath ("What needs you", "Details"). No box round it: groups
/// are told apart by space. A small action that belongs to the whole group sits at the heading's trailing end.
struct MacGroup<Trailing: View, Content: View>: View {
    let heading: String
    @ViewBuilder var trailing: Trailing
    @ViewBuilder var content: Content

    init(_ heading: String, @ViewBuilder trailing: () -> Trailing, @ViewBuilder content: () -> Content) {
        self.heading = heading
        self.trailing = trailing()
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .center, spacing: MacSpace.xs) {
                Text(heading)
                    .macText(.heading)
                    .foregroundStyle(MacPalette.ink)
                    .accessibilityAddTraits(.isHeader)
                Spacer(minLength: MacSpace.xs)
                trailing
            }
            .frame(minHeight: MacSpace.xl)
            .padding(.bottom, MacSpace.xs)
            MacHairline()
            MacRows { content }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Rows with a hairline between them and none after the last: the rows inside (`macRow()`, an add row) leave their
/// own rule to it, and it draws one under each row that has another row after it. Whatever else is in the group (a
/// heading, a line, a picture) gets no rule. A group's or a panel's padding ends it, never a stray rule.
struct MacRows<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Group(subviews: content.environment(\.macRowsManaged, true)) { subviews in
                let lastRow = subviews.lastIndex { $0.containerValues.macRow }
                ForEach(Array(subviews.enumerated()), id: \.element.id) { i, row in
                    row.overlay(alignment: .bottom) {
                        if row.containerValues.macRow, let lastRow, i < lastRow { MacHairline() }
                    }
                }
            }
        }
    }
}

extension ContainerValues {
    /// A row of a group (it takes a rule under it when another row follows).
    @Entry var macRow = false
}

extension EnvironmentValues {
    /// Whether a row draws its own rule under it (false where it's told no row follows).
    @Entry var macRowSeparator = true
    /// Inside `MacRows`, which draws the rules between its rows itself.
    @Entry var macRowsManaged = false
}

private struct MacRowRule: ViewModifier {
    let vertical: CGFloat
    @Environment(\.macRowSeparator) private var separated
    @Environment(\.macRowsManaged) private var managed

    func body(content: Content) -> some View {
        content
            .padding(.vertical, vertical)
            .frame(maxWidth: .infinity, alignment: .leading)
            .overlay(alignment: .bottom) { if separated && !managed { MacHairline() } }
            .containerValue(\.macRow, true)
    }
}

extension MacGroup where Trailing == EmptyView {
    init(_ heading: String, @ViewBuilder content: () -> Content) {
        self.init(heading, trailing: { EmptyView() }, content: content)
    }
}

/// A group's footer: Small ink 2, wrapping, and never ending on one word alone (its last two words kept together;
/// docs/app.md, Type: a line breaks between phrases).
struct MacFooter: View {
    let text: String
    init(_ text: String) { self.text = text }

    var body: some View {
        Text(Wording.keepLastWords(text)).macText(.small).foregroundStyle(MacPalette.ink2)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// Running words of more than one sentence (docs/app.md, Type: "Two sentences that each fit a line break between
/// them"): on one line where the whole fits, else each sentence starts a line of its own, and one too long for a line
/// wraps with its last words kept together.
struct MacSentenceLines: View {
    let text: String
    init(_ text: String) { self.text = text }

    /// The sentences, each with its full stop: "Your calendars, to-dos and the family's pages." and "It looks…".
    static func sentences(_ text: String) -> [String] {
        var out: [String] = []
        var current = ""
        let words = text.split(separator: " ", omittingEmptySubsequences: true)
        for (i, word) in words.enumerated() {
            current += current.isEmpty ? String(word) : " " + word
            let next = i + 1 < words.count ? words[i + 1] : nil
            if let last = word.last, ".?!".contains(last), next?.first?.isUppercase ?? true {
                out.append(current)
                current = ""
            }
        }
        if !current.isEmpty { out.append(current) }
        return out
    }

    var body: some View {
        ViewThatFits(in: .horizontal) {
            Text(text).fixedSize()
            VStack(alignment: .leading, spacing: 0) {
                ForEach(Array(Self.sentences(text).enumerated()), id: \.offset) { _, sentence in
                    Text(Wording.keepLastWords(sentence)).fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }
}

extension View {
    /// A row in a group: its room above and below, and the hairline under it when another row follows (`MacRows`).
    func macRow(_ vertical: CGFloat = MacSpace.xs) -> some View {
        modifier(MacRowRule(vertical: vertical))
    }

    /// A sentence in a group that isn't a row: what a group says when it is empty.
    func macGroupLine() -> some View {
        self
            .macText(.body)
            .foregroundStyle(MacPalette.ink2)
            .padding(.vertical, MacSpace.s)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// A place's bar across the top of the window: its title and its buttons, over a hairline.
    func macBar() -> some View {
        self
            .padding(.horizontal, MacSpace.l)
            .frame(height: 56)
            .background(MacPalette.sheet)
            .overlay(alignment: .bottom) { MacHairline() }
    }
}

/// A text field in a page or a sheet, drawn as the app's own surfaces are: the typing in Onest on the row's white in
/// a continuous rounded box, with an ink edge that reads on the paper (a place's, a modal's), on a card's white and
/// on the inspector's cream alike, and a deeper, thicker edge while it's being typed in. The title is what VoiceOver
/// says, and the placeholder when there's no example.
struct MacField: View {
    let title: String
    @Binding var text: String
    /// An example to show while it's empty, when the title isn't the placeholder.
    var prompt: String?
    /// The type it's typed in (a sheet's title field is Lead).
    var style: MacTypeStyle = .body
    @FocusState private var typing: Bool

    init(_ title: String, text: Binding<String>, prompt: String? = nil, style: MacTypeStyle = .body) {
        self.title = title
        _text = text
        self.prompt = prompt
        self.style = style
    }

    var body: some View {
        TextField(title, text: $text, prompt: Text(prompt ?? title).foregroundStyle(MacPalette.ink3))
            .textFieldStyle(.plain)
            .labelsHidden()
            .font(.mac(style))
            .foregroundStyle(MacPalette.ink)
            .focused($typing)
            .macFieldBox(typing: typing, lead: style == .lead)
            // A click anywhere in the box, its margins too, starts typing.
            .onTapGesture { typing = true }
    }
}

/// A field's box: its measures and its edge at rest and while typing.
enum MacFieldBox {
    static let radius: CGFloat = 10
    static let horizontal: CGFloat = 12
    /// The room over and under the typing: a little more round a Lead field (a sheet's title, a list's Add).
    static func vertical(lead: Bool) -> CGFloat { lead ? 9 : 7 }
    /// The edge at rest: ink, a little over the hairline's strength, so the box shows on white as on the paper.
    static let edge = 0.2
    /// The edge while typing.
    static let typingEdge = 0.5
}

private struct MacFieldBoxed: ViewModifier {
    let typing: Bool
    let lead: Bool

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: MacFieldBox.radius, style: .continuous)
        content
            .padding(.horizontal, MacFieldBox.horizontal)
            .padding(.vertical, MacFieldBox.vertical(lead: lead))
            .background(MacPalette.row, in: shape)
            .overlay(shape.strokeBorder(MacPalette.ink.opacity(typing ? MacFieldBox.typingEdge : MacFieldBox.edge), lineWidth: typing ? 1.5 : 1))
            .contentShape(shape)
            .animation(.easeOut(duration: 0.12), value: typing)
    }
}

extension View {
    /// Draws a plain text field (or a secure one) in the app's field box: `MacField`'s own, for a field that can't be
    /// one.
    func macFieldBox(typing: Bool, lead: Bool = false) -> some View {
        modifier(MacFieldBoxed(typing: typing, lead: lead))
    }
}

/// A wait that must be said: "Catching up…" in ink 2, never a spinner over what was last shown.
struct MacCatchingUp: View {
    var words = "Catching up…"

    var body: some View {
        Text(words)
            .macText(.body)
            .foregroundStyle(MacPalette.ink2)
    }
}

/// The rule beside an event on Today, the calendar and a page: in the colour of each person it's for, side by
/// side; for no one, ink 3. A calendar's own colour stays on the event's own sheet and as a dot beside its name.
struct MacPersonRule: View {
    let colours: [Color]

    var body: some View {
        VStack(spacing: 1) {
            if colours.isEmpty {
                RoundedRectangle(cornerRadius: 1.5).fill(MacPalette.ink3)
            } else {
                ForEach(Array(colours.enumerated()), id: \.offset) { _, colour in
                    RoundedRectangle(cornerRadius: 1.5).fill(colour)
                }
            }
        }
        .frame(width: 3)
        .accessibilityHidden(true)
    }

    /// The rule's colours for an event: each person it's for (the core's `forWhom`: the people said on it, or with
    /// nobody said its calendar's person), else Homefellow's gold, else the imported calendar's own colour (so
    /// Apple/Google Calendar colours stay intact across Day, Week, Month, and Today).
    static func colours(for item: AgendaItem, in store: HomeStore) -> [Color] {
        func colour(_ whom: Whom?) -> String? { whom.flatMap { $0.colour ?? store.entity($0.entity)?.colour } }
        let people = item.forWhom.compactMap { colour($0) }.map { MacPalette.person($0) }
        if !people.isEmpty { return people }
        if item.isHomefellows { return [MacPalette.gold] }
        if let hex = item.calendar?.colour { return [MacPalette.calendar(hex)] }
        return []
    }
}

/// An event's row: the rule in its people's colours, the title (on a pale ground for Homefellow's own), then the
/// time, who it's for and the place in ink 2.
struct MacEventRow: View {
    let item: AgendaItem
    let store: HomeStore

    private var title: String {
        item.isBusyOnly ? "\(item.calendar?.busyOwner?.name ?? "Someone") is busy" : (item.title ?? "Event")
    }

    private var secondLine: String {
        let names = ListFormatter.localizedString(byJoining: item.forWhom.compactMap(\.name))
        let place = item.place.flatMap { $0.isEmpty ? nil : $0 }
        return [Wording.time(item), names.isEmpty ? nil : names, place].compactMap { $0 }.joined(separator: " · ")
    }

    var body: some View {
        HStack(alignment: .top, spacing: MacSpace.s) {
            MacPersonRule(colours: MacPersonRule.colours(for: item, in: store))
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .macText(.item)
                    .foregroundStyle(MacPalette.ink)
                    .padding(.horizontal, item.isHomefellows ? MacSpace.xxs : 0)
                    .background(item.isHomefellows ? MacPalette.sunPale : .clear, in: RoundedRectangle(cornerRadius: 4))
                Text(secondLine)
                    .macText(.body)
                    .foregroundStyle(MacPalette.ink2)
                    .lineLimit(1)
            }
            Spacer(minLength: 0)
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.vertical, MacSpace.xs)
        .contentShape(Rectangle())
    }
}

/// A star in the sun: a chore's, a child's count, a goal's track. Its number beside it is ink.
struct MacStar: View {
    var size: CGFloat = 12
    /// The sun, but for a star on a chosen capsule in the dark look (cream there), which takes the navy to read.
    var colour: Color = MacPalette.sun

    var body: some View {
        Image(systemName: "star.fill")
            .font(.system(size: size, weight: .semibold))
            .foregroundStyle(colour)
            .accessibilityHidden(true)
    }
}

/// The circle that ticks a to-do, a chore or something on a list: an ink ring, filled ink with a tick once done.
struct MacCheck: View {
    var done = false
    /// A child's ticked chore is filled in their own colour.
    var fill: Color = MacPalette.ink

    var body: some View {
        Image(systemName: done ? "checkmark.circle.fill" : "circle")
            .font(.system(size: 18))
            .foregroundStyle(done ? fill : MacPalette.ink2)
            .frame(width: MacSpace.l, height: MacSpace.l)
            .contentShape(Rectangle())
    }
}

/// The one main button on a screen or sheet: the sun, with an ink label (docs/app.md, "The sun means").
struct MacPrimaryButtonStyle: ButtonStyle {
    /// While it waits (nothing typed yet): the sun at 40%, its words at 70%, in light and dark alike (the one waiting
    /// look every platform shares).
    static let waitingFill = 0.4
    static let waitingWords = 0.7

    func makeBody(configuration: Configuration) -> some View {
        MacPrimaryButtonBody(configuration: configuration)
    }
}

/// The sun, and while it waits the same sun at `waitingFill` with its ink words at `waitingWords`.
private struct MacPrimaryButtonBody: View {
    let configuration: ButtonStyleConfiguration
    @Environment(\.isEnabled) private var isEnabled
    /// Large in a flow's strip (setup): the guide's wide main button, the same width on every step.
    @Environment(\.controlSize) private var size
    @Environment(\.macPrimaryLeast) private var least

    var body: some View {
        let waiting = !isEnabled
        let large = size == .large
        configuration.label
            .font(.mac(.item))
            .lineLimit(1)
            .fixedSize()
            .foregroundStyle(MacPalette.fixedInk.opacity(waiting ? MacPrimaryButtonStyle.waitingWords : 1))
            .padding(.horizontal, large ? MacSpace.l : MacSpace.m)
            .frame(minWidth: large && least > 0 ? least : nil, minHeight: large ? 40 : MacSpace.xl)
            .background(
                Capsule(style: .continuous)
                    .fill(MacPalette.sun.opacity(waiting ? MacPrimaryButtonStyle.waitingFill : configuration.isPressed ? 0.8 : 1))
            )
            // Under the pointer the sun deepens a little (MacHover); while it waits it doesn't.
            .macHoverLayer(.tile(.capsule), pressed: false)
            .contentShape(Capsule(style: .continuous))
    }
}

/// A destructive action set apart at a footer's leading edge or alone at a form's foot: the Mac's borderless button
/// with the destructive role, its words error red (never styled like Cancel or Save beside it). What it removes is
/// confirmed in an alert.
struct MacDestructiveButtonStyle: PrimitiveButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Button(configuration)
            .buttonStyle(.borderless)
            .font(.mac(.item))
            .foregroundStyle(MacPalette.error)
    }
}

extension PrimitiveButtonStyle where Self == MacDestructiveButtonStyle {
    static var macDestructive: MacDestructiveButtonStyle { MacDestructiveButtonStyle() }
}

/// The app's one capsule: an inline action ("Connect", "Invite"), a page's detail chip ("Birthday"), a day or an
/// answer to choose. Ink words in a capsule of the row's white with an ink edge (so it reads on the paper, on a card
/// and in a modal alike), 30 pt high on one baseline; chosen, filled ink with sheet words. The whole capsule is the
/// button's own drawing (no second shape behind it).
struct MacCapsuleButtonStyle: ButtonStyle {
    var chosen = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.mac(.item))
            .lineLimit(1)
            .fixedSize()
            .foregroundStyle(chosen ? MacPalette.sheet : MacPalette.ink)
            .padding(.horizontal, MacSpace.s)
            .frame(height: 30)
            .background(Capsule(style: .continuous).fill(chosen ? MacPalette.ink : MacPalette.row))
            .overlay(Capsule(style: .continuous).strokeBorder(chosen ? Color.clear : MacPalette.ink.opacity(0.22), lineWidth: 1))
            // Its fill deepens under the pointer and more while pressed (MacHover); a chosen one, filled ink, dims.
            .macHoverLayer(.tile(.capsule), pressed: configuration.isPressed, chosen: chosen)
            .contentShape(Capsule(style: .continuous))
            .opacity(chosen && configuration.isPressed ? 0.7 : 1)
            .modifier(MacDimWhenDisabled())
            .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

extension ButtonStyle where Self == MacCapsuleButtonStyle {
    static var macCapsule: MacCapsuleButtonStyle { MacCapsuleButtonStyle() }
    static func macCapsule(chosen: Bool) -> MacCapsuleButtonStyle { MacCapsuleButtonStyle(chosen: chosen) }
}

/// Every other button (Cancel, Back, Change picture): the quiet capsule, the row's white with an ink edge and ink
/// words in Onest, the height of the sun beside it, so a foot's Cancel, a header's quiet capsule and a button in a
/// form are one family and never the system's grey bezel. Its fill deepens under the pointer and while pressed
/// (MacHover); a destructive role turns its words the error's red; one that can't be pressed yet is dimmed.
struct MacPushButtonStyle: ButtonStyle {
    /// As wide as the room it's given (two ways in, one over the other in a card), its words in its middle.
    var wide = false

    func makeBody(configuration: Configuration) -> some View {
        MacPushButtonBody(configuration: configuration, wide: wide)
    }

    /// A header control's height (`MacHeaderControl.height`), and the sun's.
    static let height: CGFloat = 32
}

private struct MacPushButtonBody: View {
    let configuration: ButtonStyleConfiguration
    let wide: Bool
    /// Large in a flow's strip (setup), beside the sun at its large size.
    @Environment(\.controlSize) private var size

    var body: some View {
        let shape = Capsule(style: .continuous)
        let large = size == .large
        configuration.label
            .font(.mac(.item))
            .lineLimit(1)
            .minimumScaleFactor(wide ? 0.9 : 1)
            .fixedSize(horizontal: !wide, vertical: true)
            .foregroundStyle(configuration.role == .destructive ? MacPalette.error : MacPalette.ink)
            .padding(.horizontal, large ? MacSpace.m : wide ? MacSpace.xs : 14)
            .frame(maxWidth: wide ? .infinity : nil)
            .frame(height: large ? 40 : MacPushButtonStyle.height)
            .background(shape.fill(MacPalette.row))
            .overlay(shape.strokeBorder(MacPalette.ink.opacity(MacFieldBox.edge), lineWidth: 1))
            .macHoverLayer(.tile(.capsule), pressed: configuration.isPressed)
            .contentShape(shape)
            .modifier(MacDimWhenDisabled())
    }
}

/// A button that can't be pressed yet is there from the start, dimmed.
private struct MacDimWhenDisabled: ViewModifier {
    @Environment(\.isEnabled) private var isEnabled

    func body(content: Content) -> some View {
        content.opacity(isEnabled ? 1 : 0.45)
    }
}

extension ButtonStyle where Self == MacPrimaryButtonStyle {
    static var macPrimary: MacPrimaryButtonStyle { MacPrimaryButtonStyle() }
}

extension ButtonStyle where Self == MacPushButtonStyle {
    static var macPush: MacPushButtonStyle { MacPushButtonStyle() }
    static func macPush(wide: Bool) -> MacPushButtonStyle { MacPushButtonStyle(wide: wide) }
}

// `String.trimmed` comes from the iPhone's SetupDraft.swift, compiled here (project.yml).

/// A list column beside its detail, inside the window's detail with a sidebar.
/// The list a fixed width on paper, a hairline, the detail taking the rest.
struct MacColumns<List: View, Detail: View>: View {
    let listWidth: CGFloat
    @ViewBuilder var list: List
    @ViewBuilder var detail: Detail

    var body: some View {
        // The list gives way first in a narrow window (never below 220 pt), and the detail can always shrink to what's
        // left, so nothing runs off the window's edge or under the sidebar.
        GeometryReader { geo in
            let width = MacColumnsWidth.list(preferred: listWidth, available: geo.size.width)
            HStack(spacing: 0) {
                // Its paper stops at the toolbar: the toolbar is one surface across the column and the detail.
                list
                    .frame(width: width)
                    .frame(maxHeight: .infinity)
                    .clipped()
                MacVerticalHairline()
                detail
                    .frame(minWidth: 0, maxWidth: .infinity, maxHeight: .infinity)
            }
        }
    }
}

enum MacColumnsWidth {
    /// The list column's width: its own, until the detail would have less than 420 pt; then narrower, to 220.
    static func list(preferred: CGFloat, available: CGFloat) -> CGFloat {
        max(220, min(preferred, available - 1 - 420))
    }
}
