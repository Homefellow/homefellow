import SwiftUI

// The modal kit (docs/app.md, On a Mac: "A sheet"): every sheet, dialog and popover that asks or shows something is
// drawn from these, so none is a screen's own copy of them. A modal stands on the warm paper as a place does: its
// name in Gloock with a round close at its top trailing corner, its groups as the row's white cards (a grouped form
// is those cards too, `MacCardFormStyle`), its own fields and choices white on the paper, and one foot under a
// hairline: what's set apart at its leading edge, then Cancel and the sun.

/// A modal's measures.
enum MacModal {
    /// Its words' and its cards' edge, from the sheet's sides.
    static let margin: CGFloat = MacSpace.l
    /// The close's side, and its room from the sheet's top and trailing edge.
    static let closeSide: CGFloat = 28
    static let closeInset: CGFloat = 14
    /// Between two groups in its middle.
    static let gap: CGFloat = MacSpace.m
    /// The room under its middle, over the foot's hairline (or the sheet's own foot).
    static let bottom: CGFloat = 20
    /// A group's card: its radius, a row's least height, and a row's room at its sides.
    static let cardRadius: CGFloat = 12
    static let rowHeight: CGFloat = 40
    static let rowInset: CGFloat = 14
    /// The foot's buttons' room over and under; its whole height (the buttons stand at a header control's height).
    static let footPadding: CGFloat = 14
    static var footHeight: CGFloat { MacHeaderControl.height + 2 * footPadding }
    /// The head's height when its name takes one line: the close, its room above, and the room under it.
    static var headHeight: CGFloat { closeInset + closeSide + MacSpace.s }
}

extension EnvironmentValues {
    /// Set by a modal on its middle: whether it has scrolled, so its head draws a hairline under itself.
    @Entry var macModalScrolled: Binding<Bool>? = nil
}

// MARK: The head

/// A modal's close: a round × at its top trailing corner. Where the foot has no Cancel, it takes Escape.
struct MacModalClose: View {
    var escapes = false
    let action: () -> Void

    var body: some View {
        let button = Button(action: action) { Image(systemName: "xmark") }
            .buttonStyle(MacHeaderSymbolStyle(kind: .quiet, side: MacModal.closeSide))
            .help(escapes ? "Close (Esc)" : "Close")
            .accessibilityLabel("Close")
        if escapes { button.keyboardShortcut(.cancelAction) } else { button }
    }
}

/// A modal's head: its name in Gloock (the modal's one display line), one quiet line under it, and at its trailing
/// end what it offers beside the close (Edit, More), then the close.
struct MacModalHeader<Accessory: View>: View {
    let title: String
    var subtitle: String?
    var escapes = false
    var close: (() -> Void)?
    @ViewBuilder var accessory: Accessory

    init(_ title: String, subtitle: String? = nil, escapes: Bool = false, close: (() -> Void)?, @ViewBuilder accessory: () -> Accessory) {
        self.title = title
        self.subtitle = subtitle
        self.escapes = escapes
        self.close = close
        self.accessory = accessory()
    }

    var body: some View {
        HStack(alignment: .top, spacing: MacSpace.xs) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title)
                    .macText(.title)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(2)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityAddTraits(.isHeader)
                if let subtitle, !subtitle.isEmpty {
                    Text(subtitle).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                }
            }
            // The name's first line on the close's centre line.
            .padding(.top, 1)
            Spacer(minLength: MacSpace.xs)
            accessory
            if let close { MacModalClose(escapes: escapes, action: close) }
        }
        .padding(.leading, MacModal.margin)
        .padding(.trailing, MacModal.closeInset)
        .padding(.top, MacModal.closeInset)
        .padding(.bottom, MacSpace.s)
    }
}

extension MacModalHeader where Accessory == EmptyView {
    init(_ title: String, subtitle: String? = nil, escapes: Bool = false, close: (() -> Void)?) {
        self.init(title, subtitle: subtitle, escapes: escapes, close: close, accessory: { EmptyView() })
    }
}

// MARK: The foot

/// What went wrong, said in the modal: the words in the error's red after its mark, wrapping.
struct MacModalFailure: View {
    let words: String
    init(_ words: String) { self.words = words }

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            Image(systemName: "exclamationmark.circle.fill").font(.system(size: 12, weight: .semibold)).accessibilityHidden(true)
            Text(words).macText(.body).fixedSize(horizontal: false, vertical: true)
        }
        .foregroundStyle(MacPalette.error)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A modal's foot, under a hairline: a failure said over its buttons; what's set apart (Remove…, What for?, Back) at
/// the leading edge; then, trailing, quiet words that go on another way (Skip, Add now), Cancel (Escape) and the sun
/// (Return). Every sheet's, and a popover's that asks.
struct MacSheetFoot<Leading: View, Beside: View>: View {
    var failure: String?
    var cancelTitle: String
    let leading: Leading
    let beside: Beside
    let cancel: (() -> Void)?
    let main: () -> (title: String, enabled: Bool, action: () -> Void)?

    init(failure: String? = nil, cancelTitle: String = "Cancel", @ViewBuilder leading: () -> Leading, @ViewBuilder beside: () -> Beside,
         cancel: (() -> Void)?, main: @escaping () -> (title: String, enabled: Bool, action: () -> Void)?) {
        self.failure = failure
        self.cancelTitle = cancelTitle
        self.leading = leading()
        self.beside = beside()
        self.cancel = cancel
        self.main = main
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            MacHairline()
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                if let failure { MacModalFailure(failure) }
                HStack(spacing: MacSpace.xs) {
                    leading
                    Spacer(minLength: MacSpace.xs)
                    HStack(spacing: MacSpace.m) { beside }.padding(.trailing, MacSpace.xs)
                    if let cancel {
                        Button(cancelTitle, action: cancel)
                            .buttonStyle(.macPush)
                            .keyboardShortcut(.cancelAction)
                    }
                    if let main = main() {
                        Button(main.title, action: main.action)
                            .buttonStyle(.macPrimary)
                            .keyboardShortcut(.defaultAction)
                            .disabled(!main.enabled)
                    }
                }
            }
            .padding(.horizontal, MacModal.margin)
            .padding(.vertical, MacModal.footPadding)
        }
    }
}

extension MacSheetFoot where Beside == EmptyView {
    /// Something set apart at the leading edge, then Cancel and the sun.
    init(failure: String? = nil, cancelTitle: String = "Cancel", @ViewBuilder leading: () -> Leading, cancel: (() -> Void)?,
         main: @escaping () -> (title: String, enabled: Bool, action: () -> Void)?) {
        self.init(failure: failure, cancelTitle: cancelTitle, leading: leading, beside: { EmptyView() }, cancel: cancel, main: main)
    }
}

extension MacSheetFoot where Leading == EmptyView, Beside == EmptyView {
    /// Cancel and the sun, nothing set apart.
    init(failure: String? = nil, cancelTitle: String = "Cancel", cancel: (() -> Void)?,
         main: @escaping () -> (title: String, enabled: Bool, action: () -> Void)?) {
        self.init(failure: failure, cancelTitle: cancelTitle, leading: { EmptyView() }, beside: { EmptyView() }, cancel: cancel, main: main)
    }

    /// One button: Done, on a modal whose changes are kept as they're made (its close takes Escape).
    init(done title: String = "Done", failure: String? = nil, enabled: Bool = true, action: @escaping () -> Void) {
        self.init(failure: failure, leading: { EmptyView() }, beside: { EmptyView() }, cancel: nil, main: { (title, enabled, action) })
    }
}

// MARK: The sheet

/// How a modal's middle takes its height.
enum MacModalScroll {
    /// As tall as what it holds.
    case none
    /// As tall as what it holds up to this, then it scrolls.
    case fits(CGFloat)
    /// It fills the modal's own height and scrolls.
    case fills
}

/// A modal: its head, its middle and its foot on the paper, at its width. The middle's groups stand `MacModal.gap`
/// apart on the modal's margin; `margins: false` for a middle that brings its own (a form, `macSheetForm()`).
struct MacModalSheet<Accessory: View, Content: View, Foot: View>: View {
    let title: String
    var subtitle: String?
    let width: CGFloat
    var height: CGFloat?
    var scroll: MacModalScroll
    var margins: Bool
    var spacing: CGFloat
    var escapes: Bool
    let close: () -> Void
    let accessory: Accessory
    let content: Content
    let foot: Foot
    /// While something that can't be stopped is under way (a home going across to a new device), there's no close.
    var closeHidden = false

    @State private var scrolled = false

    init(_ title: String, subtitle: String? = nil, width: CGFloat, height: CGFloat? = nil, scroll: MacModalScroll = .none,
         margins: Bool = true, spacing: CGFloat = MacModal.gap, escapes: Bool = false, close: @escaping () -> Void,
         @ViewBuilder accessory: () -> Accessory, @ViewBuilder content: () -> Content, @ViewBuilder foot: () -> Foot) {
        self.title = title
        self.subtitle = subtitle
        self.width = width
        self.height = height
        self.scroll = scroll
        self.margins = margins
        self.spacing = spacing
        self.escapes = escapes
        self.close = close
        self.accessory = accessory()
        self.content = content()
        self.foot = foot()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            MacModalHeader(title, subtitle: subtitle, escapes: escapes, close: closeHidden ? nil : close) { accessory }
                // The head's height holds when the close is away, so nothing moves under it.
                .frame(minHeight: MacModal.headHeight, alignment: .top)
                .overlay(alignment: .bottom) { if scrolled { MacHairline() } }
            switch scroll {
            case .none:
                // Given a height of its own, its middle takes what the head and the foot leave.
                if height != nil { middle.frame(maxHeight: .infinity, alignment: .top) } else { middle }
            case .fits(let most):
                MacSheetScroll(fitsUpTo: most, modalMiddle: true) { middle }
            case .fills:
                MacSheetScroll(modalMiddle: true) { middle }
            }
            foot
        }
        .environment(\.macModalScrolled, $scrolled)
        .macModal(width: width, height: height)
    }

    /// Hides the close while something that can't be stopped is under way.
    func closeHidden(_ hidden: Bool) -> MacModalSheet {
        var copy = self
        copy.closeHidden = hidden
        return copy
    }

    private var middle: some View {
        VStack(alignment: .leading, spacing: spacing) { content }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, margins ? MacModal.margin : 0)
            // Room over the first field, so its edge while typing is whole under the head.
            .padding(.top, MacSpace.xxs)
            .padding(.bottom, margins ? MacModal.bottom : 0)
    }
}

extension MacModalSheet where Accessory == EmptyView {
    init(_ title: String, subtitle: String? = nil, width: CGFloat, height: CGFloat? = nil, scroll: MacModalScroll = .none,
         margins: Bool = true, spacing: CGFloat = MacModal.gap, escapes: Bool = false, close: @escaping () -> Void,
         @ViewBuilder content: () -> Content, @ViewBuilder foot: () -> Foot) {
        self.init(title, subtitle: subtitle, width: width, height: height, scroll: scroll, margins: margins, spacing: spacing,
                  escapes: escapes, close: close, accessory: { EmptyView() }, content: content, foot: foot)
    }
}

extension MacModalSheet where Accessory == EmptyView, Foot == EmptyView {
    /// A modal with no foot: something to read or choose from, closed by its × (which takes Escape).
    init(_ title: String, subtitle: String? = nil, width: CGFloat, height: CGFloat? = nil, scroll: MacModalScroll = .none,
         margins: Bool = true, spacing: CGFloat = MacModal.gap, close: @escaping () -> Void, @ViewBuilder content: () -> Content) {
        self.init(title, subtitle: subtitle, width: width, height: height, scroll: scroll, margins: margins, spacing: spacing,
                  escapes: true, close: close, accessory: { EmptyView() }, content: content, foot: { EmptyView() })
    }
}

extension View {
    /// A modal's own surface: the paper, at its width (and its height, when it has one of its own).
    func macModal(width: CGFloat? = nil, height: CGFloat? = nil) -> some View {
        self
            .frame(width: width, height: height)
            .background(MacPalette.paper)
    }

    /// A popover's surface: the paper, its arrow with it.
    func macPopoverPaper() -> some View {
        background { MacPalette.paper.scaleEffect(1.6) }
    }
}

// MARK: Groups

/// A group in a modal's middle, outside a form: a heading, the row's white card with its rows (a hairline between
/// them, as a card form's section), and one quiet line under it. The system's own controls in it take the card
/// form's look.
struct MacModalGroup<Content: View>: View {
    var heading: String?
    var footer: String?
    @ViewBuilder var content: Content

    init(_ heading: String? = nil, footer: String? = nil, @ViewBuilder content: () -> Content) {
        self.heading = heading
        self.footer = footer
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let heading { MacModalHeading(heading) }
            MacCardRows { content }
            if let footer { MacFooter(footer).padding(.horizontal, 2) }
        }
        .macCardRowControls()
    }
}

/// Rows that bring their own height and rule (`macRow()`, an option row, a row to choose) in one card, which may
/// scroll inside itself.
struct MacRowsCard<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        MacRows { content }
            .padding(.horizontal, MacModal.rowInset)
            .padding(.vertical, 2)
            .frame(maxWidth: .infinity, alignment: .leading)
            .macCard(radius: MacModal.cardRadius)
    }
}

/// A card's rows: each at least a row's height on the card's inset, a hairline between two (none after the last),
/// on the row's white. Nothing when there are no rows.
struct MacCardRows<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        Group(subviews: content) { rows in
            if !rows.isEmpty {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(Array(rows.enumerated()), id: \.element.id) { i, row in
                        row
                            .padding(.vertical, 6)
                            .frame(maxWidth: .infinity, minHeight: MacModal.rowHeight, alignment: .leading)
                            .padding(.horizontal, MacModal.rowInset)
                            .overlay(alignment: .bottom) {
                                if i < rows.count - 1 { MacHairline().padding(.leading, MacModal.rowInset) }
                            }
                    }
                }
                .macCard(radius: MacModal.cardRadius)
            }
        }
    }
}

extension View {
    /// The look the system's own controls take in a card's rows: a labelled control its label leading and itself
    /// trailing, a switch the small navy one, a field plain, a menu its words and chevrons with no grey bezel.
    func macCardRowControls() -> some View {
        self
            .labeledContentStyle(MacRowLabeledStyle())
            .toggleStyle(MacRowSwitchStyle())
            .textFieldStyle(.plain)
            .buttonStyle(.borderless)
            .font(.mac(.item))
            .tint(MacPalette.controlTint)
    }
}

/// A group's heading in a modal: Onest SemiBold in ink, a hair in from the card's edge.
struct MacModalHeading: View {
    let words: String
    init(_ words: String) { self.words = words }

    var body: some View {
        Text(words).macText(.heading).foregroundStyle(MacPalette.ink).padding(.horizontal, 2).accessibilityAddTraits(.isHeader)
    }
}

// MARK: A form in cards

/// A sheet's form: each `Section` a heading over the row's white card on the paper, its rows a label and its control
/// with a hairline between them, and its footer one quiet line under the card. The system's own controls keep their
/// behaviour and take the app's look: a switch is the small navy one, a menu its words and chevrons with no grey
/// bezel, a value its words in ink 2.
struct MacCardFormStyle: FormStyle {
    /// A short form in a modal that takes the height of what it holds doesn't scroll: it's as tall as its cards.
    var scrolls = true

    func makeBody(configuration: Configuration) -> some View {
        let cards = VStack(alignment: .leading, spacing: MacModal.gap) {
            ForEach(sections: configuration.content) { section in
                MacFormCard(section: section)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, MacModal.margin)
        .padding(.top, MacSpace.xxs)
        .padding(.bottom, MacModal.bottom)
        return Group {
            if scrolls { MacSheetScroll(modalMiddle: true) { cards } } else { cards }
        }
        .macCardRowControls()
    }
}

private struct MacFormCard: View {
    let section: SectionConfiguration

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            section.header
                .macText(.heading)
                .foregroundStyle(MacPalette.ink)
                .padding(.horizontal, 2)
                .accessibilityAddTraits(.isHeader)
            MacCardRows { section.content }
            section.footer
                .macText(.small)
                .foregroundStyle(MacPalette.ink2)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, 2)
        }
    }
}

/// A row of a card form: its label in ink on the leading side, its control (or its value, in ink 2) trailing.
struct MacRowLabeledStyle: LabeledContentStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(alignment: .center, spacing: MacSpace.s) {
            // A label of two parts is its title and a quiet line under it ("Shared by the household", then why).
            VStack(alignment: .leading, spacing: 1) {
                Group(subviews: configuration.label) { parts in
                    ForEach(Array(parts.enumerated()), id: \.element.id) { i, part in
                        if i == 0 {
                            part.macText(.item).foregroundStyle(MacPalette.ink)
                        } else {
                            part.macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
            }
            Spacer(minLength: MacSpace.xs)
            configuration.content
                .macText(.item)
                .foregroundStyle(MacPalette.ink2)
                .multilineTextAlignment(.trailing)
        }
    }
}

/// A switch in a card form's row: its label leading, the Mac's small switch trailing, filled the ink's navy when on.
struct MacRowSwitchStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        LabeledContent {
            // The switch keeps its words for VoiceOver; the row shows them once, on its leading side.
            Toggle(isOn: configuration.$isOn) { configuration.label }
                .toggleStyle(.switch)
                .labelsHidden()
                .controlSize(.small)
                .tint(MacPalette.controlOn)
        } label: {
            configuration.label.accessibilityHidden(true)
        }
    }
}

/// A field in a card form's row: its label leading, what's typed trailing in ink (an example in ink 3 while it's
/// empty). A click anywhere on the row starts typing.
struct MacRowField: View {
    let label: String
    @Binding var text: String
    var prompt: String?
    /// More than one line of it (a greeting): it grows down between these.
    var lines: ClosedRange<Int>?
    @FocusState private var typing: Bool

    init(_ label: String, text: Binding<String>, prompt: String? = nil, lines: ClosedRange<Int>? = nil) {
        self.label = label
        _text = text
        self.prompt = prompt
        self.lines = lines
    }

    var body: some View {
        LabeledContent {
            TextField(label, text: $text, prompt: Text(prompt ?? "").foregroundStyle(MacPalette.ink3), axis: lines == nil ? .horizontal : .vertical)
                .lineLimit(lines ?? 1...1)
                .textFieldStyle(.plain)
                .labelsHidden()
                .multilineTextAlignment(.trailing)
                .font(.mac(.item))
                .foregroundStyle(MacPalette.ink)
                .focused($typing)
        } label: {
            Text(label)
        }
        .contentShape(Rectangle())
        .onTapGesture { typing = true }
    }
}

extension View {
    /// A menu (a `Picker`, a `Menu` drawn as a button) standing on the paper outside a card: its words and chevrons in
    /// the field's own white box, never the system's grey bezel.
    func macMenuBox() -> some View {
        let shape = RoundedRectangle(cornerRadius: MacFieldBox.radius, style: .continuous)
        return self
            .labelsHidden()
            .buttonStyle(.borderless)
            .font(.mac(.item))
            .tint(MacPalette.controlTint)
            .fixedSize()
            .padding(.leading, 10)
            .padding(.trailing, 6)
            .frame(height: 30)
            .background(MacPalette.row, in: shape)
            .overlay(shape.strokeBorder(MacPalette.ink.opacity(MacFieldBox.edge), lineWidth: 1))
    }
}

// MARK: Choices

/// A picture to choose (a list's, a chore's, a reward's): its symbol on the row's white with the field's edge; chosen,
/// filled ink and lifted a little. One tile for every such grid.
struct MacIconTile: View {
    let symbol: String
    let name: String
    let chosen: Bool
    let action: () -> Void

    static let side: CGFloat = 40
    static let gap: CGFloat = 7

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: MacFieldBox.radius, style: .continuous)
        Button(action: action) {
            Image(systemName: symbol)
                .font(.system(size: 16, weight: .semibold))
                .foregroundStyle(chosen ? MacPalette.sheet : MacPalette.ink)
                .frame(width: Self.side, height: Self.side)
                .background {
                    shape.fill(chosen ? MacPalette.ink : MacPalette.row)
                        .shadow(color: MacPalette.fixedInk.opacity(chosen ? 0.18 : 0), radius: 4, x: 0, y: 2)
                }
                .overlay(shape.strokeBorder(chosen ? Color.clear : MacPalette.ink.opacity(MacFieldBox.edge), lineWidth: 1))
                .contentShape(shape)
        }
        .buttonStyle(.macTileHover(.rounded(MacFieldBox.radius), active: !chosen))
        .help(name)
        .accessibilityLabel(name)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// The mark on a chosen face: a tick in an ink disc, edged in the paper, at the face's lower trailing side.
struct MacChosenBadge: View {
    var side: CGFloat = 16

    var body: some View {
        Image(systemName: "checkmark")
            .font(.system(size: side * 0.5, weight: .bold))
            .foregroundStyle(MacPalette.sheet)
            .frame(width: side, height: side)
            .background(MacPalette.ink, in: Circle())
            .overlay(Circle().strokeBorder(MacPalette.row, lineWidth: 1.5).padding(-1.5))
            .accessibilityHidden(true)
    }
}

/// Something round to choose with its name under it (a face, "Anyone"): chosen, it carries the tick and its name
/// deepens. The picture draws its own ring (`MacAvatarView`'s, in the person's colour).
struct MacFaceChoiceTile<Picture: View>: View {
    let name: String
    let chosen: Bool
    var size: CGFloat = 44
    let action: () -> Void
    @ViewBuilder var picture: Picture

    var body: some View {
        Button(action: action) {
            VStack(spacing: 6) {
                picture
                    .frame(width: size, height: size)
                    .overlay(alignment: .bottomTrailing) {
                        if chosen { MacChosenBadge(side: size >= 52 ? 18 : 16).offset(x: 2, y: 2) }
                    }
                Text(name)
                    .font(.custom(chosen ? "Onest-SemiBold" : "Onest-Regular", size: 11))
                    .foregroundStyle(chosen ? MacPalette.ink : MacPalette.ink2)
                    .multilineTextAlignment(.center)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .frame(minWidth: size + 12)
            .contentShape(Rectangle())
        }
        .buttonStyle(.macFaceHover)
        .accessibilityLabel(name)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

/// A face to choose (who a chore, an event or a to-do is for): the harmonized face, ringed in their own colour once
/// chosen (ink for something with no colour of its own), with the tick and their name under it.
struct MacFaceChoice: View {
    let store: HomeStore
    let id: RowID
    let name: String
    let picture: String?
    /// Their colour's name, where the caller has it (a chart's child); else the household's for them.
    var colour: String? = nil
    var symbol: String? = nil
    var size: CGFloat = 44
    let chosen: Bool
    let action: () -> Void

    private var ring: Color {
        (colour ?? store.entity(id)?.colour).map { MacPalette.person($0) } ?? MacPalette.ink
    }

    var body: some View {
        MacFaceChoiceTile(name: name, chosen: chosen, size: size, action: action) {
            MacAvatarView(store: store, id: id, name: name, picture: picture, ring: chosen ? ring : nil, size: size, symbol: symbol)
        }
    }
}

// MARK: Pieces a modal's head and middle share

/// Edit and More beside a modal's close: round, the close's size. In the window's toolbar they stay the system's.
struct MacRoundActions: ViewModifier {
    let round: Bool

    func body(content: Content) -> some View {
        if round { content.buttonStyle(MacHeaderSymbolStyle(side: MacModal.closeSide)) } else { content }
    }
}

/// A few lines to write (a note): the field's own box, taller, its edge deepening while it's typed in.
struct MacNoteEditor: View {
    @Binding var text: String
    /// What VoiceOver calls it.
    var name = "Note"
    var height: CGFloat = 120
    @FocusState private var typing: Bool

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: MacFieldBox.radius, style: .continuous)
        TextEditor(text: $text)
            .font(.mac(.body))
            .foregroundStyle(MacPalette.ink)
            .scrollContentBackground(.hidden)
            .focused($typing)
            .padding(.horizontal, 7)
            .padding(.vertical, MacSpace.xs)
            .frame(height: height)
            .background(MacPalette.row, in: shape)
            .overlay(shape.strokeBorder(MacPalette.ink.opacity(typing ? MacFieldBox.typingEdge : MacFieldBox.edge), lineWidth: typing ? 1.5 : 1))
            .animation(.easeOut(duration: 0.12), value: typing)
            .accessibilityLabel(name)
    }
}
