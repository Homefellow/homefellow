import SwiftUI

// The boards' shared surfaces (ADR 006, "Card surface & warmth"), so every place is drawn from one kit rather than
// each screen's own copy of it: the one card on the paper, the page's header and the controls that sit in it, a
// card's heading, the segmented pill, and the coral of now. Today, the Calendar, Home, Lists, Chores, the Address
// book, Photos and Ask all stand on these, and the iPad's, Android's and the Family Screen's boards follow them.

/// A card's measures: its radius on the paper, the radius of a tile or a chosen row inside it, its padding.
enum MacCard {
    /// A card standing on the paper.
    static let radius: CGFloat = 16
    /// A tile, a chosen row or a field inside a card.
    static let inner: CGFloat = 10
    /// A card's own padding: a panel's, and a roomier one for a page inside a card (a list, a household, a chat).
    static let padding: CGFloat = MacSpace.m
    static let roomy: CGFloat = MacSpace.l
}

/// A page on the paper: its margins, the room between its header and its cards, and between its cards.
enum MacPage {
    static let margin: CGFloat = MacSpace.l
    static let gutter: CGFloat = MacSpace.m
    /// The widest a glance place's page goes (Today's board, the Calendar, Home, Chores, Ask): in a window wider than
    /// it and its margins the page stands in the window's middle, so on a large display cards are never stretched
    /// thin and nothing is stranded at one edge. Every window a MacBook's own screen holds is narrower than this.
    static let widest: CGFloat = 1560
    /// The header's height (the Gloock line and one line under it), so every place's cards start on one line.
    static let header: CGFloat = 52
    static let foot: CGFloat = MacSpace.m
}

/// The card: the row's white (a lifted navy in dark) on the warm paper, a one-device-pixel hairline, and a soft lift
/// in the ink's own navy (a tight one that draws its edge, a wide one under it), never a grey box and never flat.
private struct MacCardSurface: ViewModifier {
    let radius: CGFloat
    /// A wash over the row's white: sun pale for Homefellow's own (a question, the family's note).
    let tint: Color?
    /// Whether what's inside is cut to the card's corners (a photo, a wash, a scrolling list).
    let clips: Bool
    @Environment(\.displayScale) private var displayScale

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius, style: .continuous)
        Group {
            if clips { content.clipShape(shape) } else { content }
        }
        .background {
            shape.fill(MacPalette.row)
                .shadow(color: MacPalette.fixedInk.opacity(0.07), radius: 0.5, x: 0, y: 0.5)
                .shadow(color: MacPalette.fixedInk.opacity(0.055), radius: 12, x: 0, y: 5)
                .overlay { if let tint { shape.fill(tint) } }
                .accessibilityHidden(true)
        }
        .overlay {
            shape.strokeBorder(MacPalette.hairline, lineWidth: 1 / max(displayScale, 1))
                .allowsHitTesting(false)
                .accessibilityHidden(true)
        }
    }
}

extension View {
    /// Stands the view on the paper as a card.
    func macCard(radius: CGFloat = MacCard.radius, tint: Color? = nil, clips: Bool = false) -> some View {
        modifier(MacCardSurface(radius: radius, tint: tint, clips: clips))
    }

    /// A tile inside a card (a child's chores, a reward, a person's column): the paper, a shade under the card's white.
    func macInset(radius: CGFloat = MacCard.inner, tint: Color? = nil) -> some View {
        background(tint ?? MacPalette.paper.opacity(0.7), in: RoundedRectangle(cornerRadius: radius, style: .continuous))
    }

    /// A place's own page on the paper: its margins, its top under the window's buttons (`MacShellView.pageTop`),
    /// and no wider than a page goes (`MacPage.widest`), in the middle of a window that is.
    func macPage(sidebarShown: Bool, foot: CGFloat = MacPage.foot) -> some View {
        self
            .padding(.horizontal, MacPage.margin)
            .padding(.top, MacShellView.pageTop(sidebarShown: sidebarShown))
            .padding(.bottom, foot)
            .frame(maxWidth: MacPage.widest + 2 * MacPage.margin)
            .frame(maxWidth: .infinity)
    }
}

/// A place's header: its name in Gloock (the place's one display line), one quiet line under it, and what the place
/// adds or switches at its trailing end, all on one centre line.
struct MacPageHeader<Accessory: View, Trailing: View>: View {
    let title: String
    var subtitle: String?
    /// The line under the title in parts, each kept whole on a line of its own when the line doesn't fit beside the
    /// header's controls (the Address book's year: who's on the list, then the cards sent and received).
    var subtitleParts: [String] = []
    /// Beside the title on its line (the Calendar's back and forward).
    @ViewBuilder var accessory: Accessory
    @ViewBuilder var trailing: Trailing

    init(_ title: String, subtitle: String? = nil, subtitleParts: [String] = [], @ViewBuilder accessory: () -> Accessory,
         @ViewBuilder trailing: () -> Trailing) {
        self.title = title
        self.subtitle = subtitle
        self.subtitleParts = subtitleParts
        self.accessory = accessory()
        self.trailing = trailing()
    }

    var body: some View {
        HStack(alignment: .center, spacing: MacSpace.m) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .macText(.display)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                    .accessibilityAddTraits(.isHeader)
                if let subtitle, !subtitle.isEmpty {
                    Group {
                        if subtitleParts.count > 1 {
                            ViewThatFits(in: .horizontal) {
                                Text(subtitle).lineLimit(1).fixedSize()
                                VStack(alignment: .leading, spacing: 0) {
                                    ForEach(Array(subtitleParts.enumerated()), id: \.offset) { _, part in
                                        Text(part).lineLimit(1)
                                    }
                                }
                            }
                        } else {
                            Text(subtitle).lineLimit(1)
                        }
                    }
                    .macText(.body)
                    .foregroundStyle(MacPalette.ink2)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(subtitle)
                }
            }
            .layoutPriority(1)
            accessory
            Spacer(minLength: MacSpace.xs)
            trailing
        }
        .frame(minHeight: MacPage.header)
    }
}

extension MacPageHeader where Accessory == EmptyView {
    init(_ title: String, subtitle: String? = nil, subtitleParts: [String] = [], @ViewBuilder trailing: () -> Trailing) {
        self.init(title, subtitle: subtitle, subtitleParts: subtitleParts, accessory: { EmptyView() }, trailing: trailing)
    }
}

extension MacPageHeader where Accessory == EmptyView, Trailing == EmptyView {
    init(_ title: String, subtitle: String? = nil) {
        self.init(title, subtitle: subtitle, accessory: { EmptyView() }, trailing: { EmptyView() })
    }
}

/// A header's controls stand at one height, so a sun, a quiet capsule, a round symbol and a segmented pill share a
/// line whatever the place.
enum MacHeaderControl {
    static let height: CGFloat = 32
}

/// A capsule in a place's header: the sun for the one thing the place adds ("New list", "Add household"), or a quiet
/// white one with a hairline (Ask, Customize, New reward); chosen, a quiet one fills with ink. On a `Button`, or a
/// `Menu` drawn as a button (`.menuStyle(.button)`).
struct MacHeaderButtonStyle: ButtonStyle {
    enum Kind { case sun, quiet }
    var kind: Kind = .quiet
    var chosen = false

    func makeBody(configuration: Configuration) -> some View {
        let filled = kind == .sun || chosen
        configuration.label
            .font(.mac(.item))
            .lineLimit(1)
            .fixedSize()
            .foregroundStyle(kind == .sun ? MacPalette.fixedInk : chosen ? MacPalette.sheet : MacPalette.ink)
            .padding(.horizontal, 14)
            .frame(height: MacHeaderControl.height)
            .background(Capsule(style: .continuous).fill(kind == .sun ? MacPalette.sun : chosen ? MacPalette.ink : MacPalette.row))
            .overlay(Capsule(style: .continuous).strokeBorder(filled ? Color.clear : MacPalette.hairline, lineWidth: 1))
            .macHoverLayer(.tile(.capsule), pressed: configuration.isPressed, chosen: chosen && kind == .quiet)
            .contentShape(Capsule(style: .continuous))
            .opacity(chosen && configuration.isPressed ? 0.7 : 1)
            .modifier(MacDimsWhenOff())
            .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// A round symbol in a place's header: the sun's `+` (Today's, the Calendar's), or a quiet white one (More).
struct MacHeaderSymbolStyle: ButtonStyle {
    var kind: MacHeaderButtonStyle.Kind = .quiet
    /// On a card's own white, the quiet one stands on the paper.
    var onCard = false
    /// Its side: a header control's, or smaller for a modal's close.
    var side: CGFloat = MacHeaderControl.height

    func makeBody(configuration: Configuration) -> some View {
        let small = side < MacHeaderControl.height
        configuration.label
            .labelStyle(.iconOnly)
            .font(.system(size: small ? 10.5 : 13, weight: kind == .sun || small ? .semibold : .medium))
            .foregroundStyle(kind == .sun ? MacPalette.fixedInk : MacPalette.ink)
            .frame(width: side, height: side)
            .background(Circle().fill(kind == .sun ? MacPalette.sun : onCard ? MacPalette.paper : MacPalette.row))
            .overlay(Circle().strokeBorder(kind == .sun ? Color.clear : MacPalette.hairline, lineWidth: 1))
            .macHoverLayer(.tile(.circle), pressed: configuration.isPressed)
            .contentShape(Circle())
            .modifier(MacDimsWhenOff())
    }
}

/// A control that can't be pressed yet is there from the start, dimmed.
private struct MacDimsWhenOff: ViewModifier {
    @Environment(\.isEnabled) private var isEnabled

    func body(content: Content) -> some View {
        content.opacity(isEnabled ? 1 : 0.45)
    }
}

extension ButtonStyle where Self == MacHeaderButtonStyle {
    /// The place's one sun.
    static var macHeaderSun: MacHeaderButtonStyle { MacHeaderButtonStyle(kind: .sun) }
    /// A quiet capsule beside it.
    static var macHeaderQuiet: MacHeaderButtonStyle { MacHeaderButtonStyle(kind: .quiet) }
    static func macHeaderQuiet(chosen: Bool) -> MacHeaderButtonStyle { MacHeaderButtonStyle(kind: .quiet, chosen: chosen) }
}

extension ButtonStyle where Self == MacHeaderSymbolStyle {
    static var macHeaderSunSymbol: MacHeaderSymbolStyle { MacHeaderSymbolStyle(kind: .sun) }
    static var macHeaderSymbol: MacHeaderSymbolStyle { MacHeaderSymbolStyle(kind: .quiet) }
    static func macHeaderSymbol(onCard: Bool) -> MacHeaderSymbolStyle { MacHeaderSymbolStyle(kind: .quiet, onCard: onCard) }
}

/// A header capsule's words with a small symbol before them ("+ New list").
struct MacHeaderLabel: View {
    let words: String
    var symbol: String = "plus"

    init(_ words: String, symbol: String = "plus") {
        self.words = words
        self.symbol = symbol
    }

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: symbol).font(.system(size: 11, weight: .semibold)).accessibilityHidden(true)
            Text(words)
        }
    }
}

/// A few views of one thing to choose between (Day, Week and Month; the card's year; a grid's order): one white pill,
/// the chosen one filled ink. Every place's is this one, at the header's height.
struct MacSegmented<Value: Hashable>: View {
    let options: [(value: Value, label: String)]
    @Binding var selection: Value
    /// On a card's own white, the pill stands on the paper.
    var onCard = false
    /// What VoiceOver calls the group ("View", "Card year").
    var name: String = ""
    /// The header's height; beside a card's own capsules (30 pt), theirs.
    var height: CGFloat = MacHeaderControl.height

    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                let chosen = option.value == selection
                Button(option.label) { selection = option.value }
                    .buttonStyle(MacSegmentStyle(chosen: chosen, height: height - 6))
            }
        }
        .padding(3)
        .background(Capsule(style: .continuous).fill(onCard ? MacPalette.paper : MacPalette.row))
        .overlay(Capsule(style: .continuous).strokeBorder(onCard ? Color.clear : MacPalette.hairline, lineWidth: 1))
        .fixedSize()
        .accessibilityElement(children: .contain)
        .accessibilityLabel(name)
    }
}

private struct MacSegmentStyle: ButtonStyle {
    let chosen: Bool
    let height: CGFloat

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.custom(chosen ? "Onest-SemiBold" : "Onest-Medium", size: 12))
            .lineLimit(1)
            .foregroundStyle(chosen ? MacPalette.sheet : MacPalette.ink2)
            .padding(.horizontal, MacSpace.s)
            .frame(height: height)
            .background(Capsule(style: .continuous).fill(chosen ? MacPalette.ink : Color.clear))
            .macHoverLayer(.tile(.capsule), pressed: configuration.isPressed, chosen: chosen)
            .contentShape(Capsule(style: .continuous))
            .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// A card's heading: its name in Onest SemiBold, how many it holds in a quiet chip, and one small action or link at
/// its trailing end.
struct MacCardHeading<Trailing: View>: View {
    let title: String
    var count: Int?
    @ViewBuilder var trailing: Trailing

    init(_ title: String, count: Int? = nil, @ViewBuilder trailing: () -> Trailing) {
        self.title = title
        self.count = count
        self.trailing = trailing()
    }

    var body: some View {
        HStack(alignment: .center, spacing: MacSpace.xs) {
            Text(title)
                .macText(.heading)
                .foregroundStyle(MacPalette.ink)
                .lineLimit(1)
                .accessibilityAddTraits(.isHeader)
            if let count, count > 0 { MacCountChip(count) }
            Spacer(minLength: MacSpace.xs)
            trailing
        }
        .frame(minHeight: MacSpace.l)
    }
}

extension MacCardHeading where Trailing == EmptyView {
    init(_ title: String, count: Int? = nil) {
        self.init(title, count: count, trailing: { EmptyView() })
    }
}

/// How many: a small number in a quiet ink-wash capsule (a card's count, a list's things to get); in the sun on the
/// chosen one.
struct MacCountChip: View {
    let count: Int
    var lit = false

    init(_ count: Int, lit: Bool = false) {
        self.count = count
        self.lit = lit
    }

    var body: some View {
        Text("\(count)")
            .font(.custom("Onest-SemiBold", size: 11))
            .monospacedDigit()
            .foregroundStyle(lit ? MacPalette.fixedInk : MacPalette.ink2)
            .padding(.horizontal, 7)
            .frame(minWidth: 20, minHeight: 18)
            .background(Capsule(style: .continuous).fill(lit ? MacPalette.sun : MacPalette.selection))
    }
}

/// A status in a few words on a soft ground of its own colour ("On the list", "Sent", "Received"), with its symbol.
struct MacStatusPill: View {
    let words: String
    let symbol: String
    var colour: Color = MacPalette.ink2

    var body: some View {
        HStack(spacing: 5) {
            Image(systemName: symbol).font(.system(size: 10, weight: .semibold)).accessibilityHidden(true)
            Text(words).macText(.small)
        }
        .foregroundStyle(colour)
        .padding(.horizontal, MacSpace.xs)
        .frame(height: 22)
        .background(Capsule(style: .continuous).fill(colour.opacity(0.12)))
        .accessibilityElement(children: .combine)
    }
}

/// A place, a card or a pane with nothing in it yet: a symbol in a soft disc, what's missing in a few plain words, one
/// line on what belongs there (by example, where that helps), and what to do about it. Centred in a pane of its own,
/// or along a card's leading edge with its actions at the trailing end.
struct MacEmptyState<Actions: View>: View {
    let symbol: String
    let title: String
    var line: String?
    /// Centred, for a place or a pane that holds nothing else; else a row in a card.
    var centred = false
    /// The disc in the sun's pale wash (something done, something to look forward to); else a quiet ink wash.
    var sunny = false
    /// Centred in a small card (a panel on Today's board, a day's hours): a smaller disc and less room round it.
    var compact = false
    @ViewBuilder var actions: Actions

    init(symbol: String, title: String, line: String? = nil, centred: Bool = false, sunny: Bool = false, compact: Bool = false,
         @ViewBuilder actions: () -> Actions) {
        self.symbol = symbol
        self.title = title
        self.line = line
        self.centred = centred
        self.sunny = sunny
        self.compact = compact
        self.actions = actions()
    }

    var body: some View {
        if centred {
            VStack(spacing: 0) {
                disc(compact ? 40 : 56, glyph: compact ? 16 : 22)
                    .padding(.bottom, compact ? MacSpace.s : MacSpace.m)
                Text(title)
                    .macText(.lead)
                    .foregroundStyle(MacPalette.ink)
                    .multilineTextAlignment(.center)
                    .accessibilityAddTraits(.isHeader)
                if let line {
                    Text(line)
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink2)
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                        .frame(maxWidth: 420)
                        .padding(.top, MacSpace.xxs)
                }
                HStack(spacing: MacSpace.xs) { actions }
                    .padding(.top, compact ? MacSpace.s : MacSpace.m)
            }
            .padding(compact ? MacSpace.s : MacSpace.l)
            .frame(maxWidth: .infinity)
        } else {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .center, spacing: MacSpace.s) {
                    words
                    Spacer(minLength: MacSpace.s)
                    HStack(spacing: MacSpace.xs) { actions }
                }
                VStack(alignment: .leading, spacing: MacSpace.s) {
                    words
                    // Under the words, on their edge (past the disc).
                    HStack(spacing: MacSpace.xs) { actions }
                        .padding(.leading, 40 + MacSpace.s)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private var words: some View {
        HStack(alignment: .center, spacing: MacSpace.s) {
            disc(40, glyph: 16)
            VStack(alignment: .leading, spacing: 1) {
                Text(title)
                    .macText(.lead)
                    .foregroundStyle(MacPalette.ink)
                    .accessibilityAddTraits(.isHeader)
                if let line {
                    Text(line)
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink2)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
    }

    private func disc(_ side: CGFloat, glyph: CGFloat) -> some View {
        Image(systemName: symbol)
            .font(.system(size: glyph, weight: .medium))
            .foregroundStyle(sunny ? MacPalette.fixedInk : MacPalette.ink2)
            .frame(width: side, height: side)
            .background(sunny ? MacPalette.sun.opacity(0.55) : MacPalette.ink.opacity(0.06), in: Circle())
            .accessibilityHidden(true)
    }
}

/// A place with nothing in it yet (no households, no collections, no to-dos): its empty state as one card of its own
/// width in the middle of the place, a little above its centre, never a window-wide white sheet round a few words.
struct MacZeroCard<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        content
            .padding(.vertical, MacSpace.s)
            .frame(maxWidth: 540)
            .macCard()
            .padding(.bottom, MacSpace.xxxl)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

extension MacEmptyState where Actions == EmptyView {
    init(symbol: String, title: String, line: String? = nil, centred: Bool = false, sunny: Bool = false, compact: Bool = false) {
        self.init(symbol: symbol, title: title, line: line, centred: centred, sunny: sunny, compact: compact, actions: { EmptyView() })
    }
}

// MARK: - The split: a collection place, edge to edge

// Homefellow's places are of two kinds (ADR 006, "Two archetypes"). A glance place (Today, the Calendar, Home, Chores,
// Ask) is cards on the warm paper under its own header. A collection place (Lists, Photos, the Address book, All
// to-dos) is a split, edge to edge: beside the navigation column an index column on the paper, and beside that the
// open item on the row's white, each flush to the window's top and foot with one hairline between them, so three
// grounds step lighter from the window's leading edge to its trailing one and no paper shows under or round anything.
// The place's name, one line and its one + stand at the head of the index; nothing is offered twice.

/// A split's measures, shared by every collection place so their heads stand on the same lines.
enum MacSplit {
    /// The index head's leading edge: a glance place's page margin, so a place's name starts in one spot everywhere.
    static let indexLeading: CGFloat = MacPage.margin
    /// The index's rows: the chosen row's card stands this far inside the column, its words on the head's edge.
    static let rowInset: CGFloat = MacSpace.s
    /// The index head: the name's line, the gap, and the one line under it. The + is 32 pt on their centre line, so
    /// with the name 30 pt from the window's top it starts 41 pt down: under the titlebar's 40 pt band, which takes
    /// the clicks over it.
    static let nameHeight: CGFloat = 32
    static let nameGap: CGFloat = 4
    static let lineHeight: CGFloat = 18
    /// Where the index head's + starts, from the window's top.
    static var actionTop: CGFloat {
        MacShellView.pageTop(sidebarShown: true) + (nameHeight + nameGap + lineHeight - MacHeaderControl.height) / 2
    }
    /// The open pane's margins, and its top: its head is 40 pt with its 32 pt controls on its centre line, so they
    /// too start 41 pt from the window's top.
    static let paneMargin: CGFloat = 28
    static let paneTop: CGFloat = 37
    static let paneHead: CGFloat = 40
    /// The pane's top under a header of its own (a narrow window, where the index is a bar over the pane).
    static let paneTopStacked: CGFloat = MacSpace.m + MacSpace.xxs
    /// The open pane's measure: what's read in it (a list's rows, a household's lines, a to-do) is no wider than
    /// this, and stands in the pane's middle once the pane is wider, with the pane's white running on to the window's
    /// edge on both sides. A row is never stretched across a wide window with its ends a hand's width apart.
    static let measure: CGFloat = 680
    /// A ruled sheet: each thing on it is this tall, and the rules run on under the last at the same pitch.
    static let rulePitch: CGFloat = 42
    /// A ruled sheet's rule: the warm brown of the palette, faint, so a sheet reads as kitchen stationery in light
    /// and dark alike (never the hairline's cool ink).
    static var rule: Color { MacPalette.person("brown").opacity(0.19) }
}

/// A collection place at full width: the index column on the paper, a hairline, and the open pane on the row's white
/// to the window's edges. (The place itself runs up under the window's toolbar, as every place does.)
struct MacSplitView<Index: View, Detail: View>: View {
    let indexWidth: CGFloat
    @ViewBuilder var index: Index
    @ViewBuilder var detail: Detail

    var body: some View {
        HStack(spacing: 0) {
            index
                .frame(width: indexWidth)
                .frame(maxHeight: .infinity, alignment: .top)
            MacVerticalHairline()
            detail
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                .background(MacPalette.row)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(MacPalette.paper)
    }
}

/// A collection place in a narrow window: its header and its switcher on the paper, a hairline, and under them the
/// open pane on the row's white, flush to the window's sides and foot.
struct MacSplitStack<Head: View, Detail: View>: View {
    @ViewBuilder var head: Head
    @ViewBuilder var detail: Detail

    var body: some View {
        VStack(spacing: 0) {
            head
                .padding(.horizontal, MacPage.margin)
                .padding(.top, MacShellView.pageTop(sidebarShown: true))
                .padding(.bottom, MacSpace.s)
                .frame(maxWidth: .infinity, alignment: .leading)
            MacHairline()
            detail
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                .background(MacPalette.row)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(MacPalette.paper)
    }
}

/// The head of a split's index: the place's name in Gloock where every place's name stands, one quiet line under it,
/// something small beside the name where the place has it (All to-dos' way back to Today), and the place's one + on
/// the centre line of the name and its line.
struct MacSplitIndexHeader<Accessory: View, Action: View>: View {
    let title: String
    var subtitle: String?
    @ViewBuilder var accessory: Accessory
    @ViewBuilder var action: Action

    init(_ title: String, subtitle: String? = nil, @ViewBuilder accessory: () -> Accessory, @ViewBuilder action: () -> Action) {
        self.title = title
        self.subtitle = subtitle
        self.accessory = accessory()
        self.action = action()
    }

    var body: some View {
        HStack(alignment: .center, spacing: MacSpace.xs) {
            VStack(alignment: .leading, spacing: MacSplit.nameGap) {
                Text(title)
                    .macText(.display)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                    .minimumScaleFactor(0.75)
                    .frame(height: MacSplit.nameHeight, alignment: .leading)
                    .accessibilityAddTraits(.isHeader)
                // The line keeps its room when a place has nothing to say in it, so the + stands where it always does.
                Text(subtitle ?? " ")
                    .macText(.body)
                    .foregroundStyle(MacPalette.ink2)
                    .lineLimit(1)
                    .frame(height: MacSplit.lineHeight, alignment: .leading)
                    .accessibilityHidden(subtitle == nil)
            }
            .layoutPriority(1)
            accessory
            Spacer(minLength: 0)
            action
        }
        .padding(.leading, MacSplit.indexLeading)
        .padding(.trailing, MacSpace.s + 2)
        .padding(.top, MacShellView.pageTop(sidebarShown: true))
        .padding(.bottom, MacSpace.s + 2)
    }
}

extension MacSplitIndexHeader where Accessory == EmptyView {
    init(_ title: String, subtitle: String? = nil, @ViewBuilder action: () -> Action) {
        self.init(title, subtitle: subtitle, accessory: { EmptyView() }, action: action)
    }
}

/// The row chosen in a split's index: a small raised card of the row's white on the index's paper, as the place
/// chosen in the navigation column is, so what's open reads straight across to its white pane.
struct MacSplitChosen: View {
    var radius: CGFloat = MacCard.inner

    var body: some View {
        MacNavChosen(shape: RoundedRectangle(cornerRadius: radius, style: .continuous))
    }
}

/// One rule of a ruled sheet.
struct MacRule: View {
    var body: some View {
        Rectangle().fill(MacSplit.rule).frame(height: 1).accessibilityHidden(true)
    }
}

/// The rules of a ruled sheet running on under what's written on it, one every `pitch`, for as much room as it's
/// given: a short list is a sheet with room to write on, never a blank white box.
struct MacRuledLines: View {
    var pitch: CGFloat = MacSplit.rulePitch

    var body: some View {
        Canvas { context, size in
            var y = pitch
            while y <= size.height + 0.5 {
                context.fill(Path(CGRect(x: 0, y: y - 1, width: size.width, height: 1)), with: .color(MacSplit.rule))
                y += pitch
            }
        }
        .accessibilityHidden(true)
    }
}

extension View {
    /// A row of a ruled sheet: the sheet's rule along its foot.
    func macRuled() -> some View {
        overlay(alignment: .bottom) { MacRule() }
    }

    /// The open pane's own margins in a split: its sides, and its top under the window's toolbar band (or, `stacked`,
    /// under the place's header in a narrow window). `measured`: something to read, kept to the pane's measure in
    /// the pane's middle (a grid of pictures takes the pane's whole width instead).
    func macSplitPane(stacked: Bool = false, foot: CGFloat = MacSpace.l, measured: Bool = false) -> some View {
        self
            .padding(.horizontal, MacSplit.paneMargin)
            .padding(.top, stacked ? MacSplit.paneTopStacked : MacSplit.paneTop)
            .padding(.bottom, foot)
            .modifier(MacSplitMeasured(on: measured))
    }

    /// What a pane holds, its own margins included, kept to the pane's measure and stood in the pane's middle.
    func macSplitMeasure() -> some View {
        modifier(MacSplitMeasured(on: true))
    }
}

private struct MacSplitMeasured: ViewModifier {
    let on: Bool

    func body(content: Content) -> some View {
        if on {
            content
                .frame(maxWidth: MacSplit.measure + 2 * MacSplit.paneMargin, alignment: .topLeading)
                .frame(maxWidth: .infinity)
        } else {
            content
        }
    }
}

/// A search or filter field drawn as a quiet capsule (the Address book's filter): the magnifier, the typing, and a
/// clear button once something's typed.
struct MacFilterField: View {
    @Binding var text: String
    let prompt: String
    /// Its width; nil takes the room it's given (the Address book's index column).
    var width: CGFloat? = 210

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(MacPalette.ink3)
                .accessibilityHidden(true)
            TextField("", text: $text, prompt: Text(prompt).foregroundStyle(MacPalette.ink3))
                .textFieldStyle(.plain)
                .font(.mac(.body))
                .foregroundStyle(MacPalette.ink)
                .accessibilityLabel(prompt)
            if !text.isEmpty {
                Button { text = "" } label: {
                    Image(systemName: "xmark.circle.fill").font(.system(size: 12)).foregroundStyle(MacPalette.ink3)
                }
                .buttonStyle(.macGlyphHover)
                .accessibilityLabel("Clear")
            }
        }
        .padding(.horizontal, MacSpace.s)
        .frame(width: width, height: 30)
        .frame(maxWidth: width == nil ? .infinity : nil)
        .background(Capsule(style: .continuous).fill(MacPalette.row))
        .overlay(Capsule(style: .continuous).strokeBorder(MacPalette.hairline, lineWidth: 1))
    }
}

/// Cards that scroll inside a page's margins: the scroll reaches a little into the margins round it, so the cards'
/// soft lift is never cut straight at the scroll's own edge.
struct MacCardScroll<Content: View>: View {
    var foot: CGFloat = MacPage.foot
    @ViewBuilder var content: Content

    private static var room: CGFloat { MacSpace.s }

    var body: some View {
        ScrollView {
            content
                .padding(.horizontal, Self.room)
                .padding(.top, MacSpace.xxs)
                .padding(.bottom, foot)
        }
        .scrollIndicators(.hidden)
        .padding(.horizontal, -Self.room)
        .padding(.top, -MacSpace.xxs)
    }
}

/// Cards or tiles in equal columns (as many as fit at `minimum` wide, never more than there are tiles), each row as
/// tall as its tallest, so side by side they end on one line: two children's cards, three rewards.
struct MacEqualGrid: Layout {
    var minimum: CGFloat
    var spacing: CGFloat = MacPage.gutter
    var maxColumns: Int = .max
    /// Whether a last row with fewer tiles shares the whole width among them (the third of three rewards, two
    /// across, runs the card's width) rather than leaving a hole beside it.
    var fillsLastRow = false

    /// The tiles in a row and how wide each is: every row `columns` across at one width, but (`fillsLastRow`) a
    /// shorter last row, whose tiles share the width.
    static func row(_ r: Int, count: Int, columns: Int, width: CGFloat, spacing: CGFloat, fillsLastRow: Bool) -> (tiles: Int, tile: CGFloat) {
        let tiles = min(columns, max(0, count - r * columns))
        let across = fillsLastRow ? max(1, tiles) : columns
        return (tiles, max(0, (width - spacing * CGFloat(across - 1)) / CGFloat(across)))
    }

    /// How many columns `count` tiles take in `width`.
    static func columns(width: CGFloat, minimum: CGFloat, spacing: CGFloat, count: Int, maxColumns: Int = .max) -> Int {
        let most = max(1, min(max(count, 1), maxColumns))
        // Offered any width at all (a stack asking what it would like), it takes every tile side by side.
        guard width.isFinite, minimum + spacing > 0 else { return most }
        let fits = Int(max(0, (width + spacing) / (minimum + spacing)))
        return max(1, min(fits, most))
    }

    private func arrange(width: CGFloat, subviews: Subviews) -> (columns: Int, rows: [(tile: CGFloat, height: CGFloat)]) {
        let columns = Self.columns(width: width, minimum: minimum, spacing: spacing, count: subviews.count, maxColumns: maxColumns)
        var rows: [(tile: CGFloat, height: CGFloat)] = []
        for (r, start) in stride(from: 0, to: subviews.count, by: columns).enumerated() {
            let tile = Self.row(r, count: subviews.count, columns: columns, width: width, spacing: spacing, fillsLastRow: fillsLastRow).tile
            let row = subviews[start..<min(start + columns, subviews.count)]
            rows.append((tile, row.map { $0.sizeThatFits(ProposedViewSize(width: tile, height: nil)).height }.max() ?? 0))
        }
        return (columns, rows)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        // With no width offered, or any width at all, the tiles stand side by side at their least width.
        let width: CGFloat
        if let offered = proposal.width, offered.isFinite {
            width = offered
        } else {
            let all = Self.columns(width: .infinity, minimum: minimum, spacing: spacing, count: subviews.count, maxColumns: maxColumns)
            width = CGFloat(all) * minimum + spacing * CGFloat(all - 1)
        }
        let rows = arrange(width: width, subviews: subviews).rows
        return CGSize(width: width, height: rows.reduce(0) { $0 + $1.height } + spacing * CGFloat(max(0, rows.count - 1)))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let placed = arrange(width: bounds.width, subviews: subviews)
        var y = bounds.minY
        for (r, row) in placed.rows.enumerated() {
            for c in 0..<placed.columns {
                let i = r * placed.columns + c
                guard i < subviews.count else { break }
                subviews[i].place(at: CGPoint(x: bounds.minX + CGFloat(c) * (row.tile + spacing), y: y),
                                  proposal: ProposedViewSize(width: row.tile, height: row.height))
            }
            y += row.height + spacing
        }
    }
}

/// Now, on a schedule: the coral of the line across today's hours, its dot and its time. One coral in light and dark,
/// warm against the navy and the cream alike, and never one of the family's own colours.
enum MacNow {
    static let colour = Color(rgb: 0xD95338)

    /// "3:36": the time on the line's pill, without am or pm (the hours beside it say which).
    static func short(_ time: WallTime) -> String {
        let hour = time.hour % 12 == 0 ? 12 : time.hour % 12
        return String(format: "%d:%02d", hour, time.minute)
    }
}

/// Now's time on its coral pill, at the head of the line.
struct MacNowPill: View {
    let words: String

    var body: some View {
        Text(words)
            .font(.custom("Onest-SemiBold", size: 10))
            .foregroundStyle(MacPalette.cream)
            .monospacedDigit()
            .lineLimit(1)
            .fixedSize()
            .padding(.horizontal, 6)
            .frame(height: 16)
            .background(MacNow.colour, in: Capsule(style: .continuous))
    }
}

extension Font {
    /// A row's title on a board (a to-do, a chore, something on a list, a list's or a collection's name): Onest
    /// Medium a point over the item's, so a board reads from across a desk.
    static let macRowTitle = Font.custom("Onest-Medium", size: 14, relativeTo: .body)
    static let macRowTitleChosen = Font.custom("Onest-SemiBold", size: 14, relativeTo: .body)
}
