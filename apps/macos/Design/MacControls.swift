import AppKit
import SwiftUI

// The Mac's own controls in the product's look, shared by every screen: a switch row (the Mac's small switch on the
// trailing edge, its label and footnote leading), the sun split into a button and its pull-down (Done | Done by…),
// the inspector's close in the window's toolbar, and the search field in it.

/// A setting that turns on or off: its label (and a footnote under it) on the leading side, the Mac's small switch
/// on the row's trailing edge, filled with the ink's navy (a lifted slate in dark) when on.
struct MacSwitchRow: View {
    let title: String
    var footnote: String?
    var symbol: String?
    @Binding var isOn: Bool

    init(_ title: String, footnote: String? = nil, symbol: String? = nil, isOn: Binding<Bool>) {
        self.title = title
        self.footnote = footnote
        self.symbol = symbol
        _isOn = isOn
    }

    var body: some View {
        HStack(alignment: .center, spacing: MacSpace.m) {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: MacSpace.xs) {
                    if let symbol { Image(systemName: symbol).foregroundStyle(MacPalette.ink2).accessibilityHidden(true) }
                    Text(title).macText(.item).foregroundStyle(MacPalette.ink)
                }
                if let footnote {
                    Text(footnote).macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                }
            }
            Spacer(minLength: MacSpace.s)
            Toggle(title, isOn: $isOn)
                .macSwitch()
        }
        .frame(minHeight: MacSpace.xl)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

extension View {
    /// The Mac's small switch with its label hidden, tinted the ink's navy (never the system blue).
    func macSwitch() -> some View {
        self
            .toggleStyle(.switch)
            .labelsHidden()
            .controlSize(.small)
            .tint(MacPalette.controlOn)
    }

    /// A control the system fills when chosen (the graphical date picker's day) in the app's tint, never the system blue.
    func macChoiceTint() -> some View {
        tint(MacPalette.controlOn)
    }
}

/// The sun split in two: the verb, and a pull-down segment (⌄) attached to it, one shape (the Mac's split button,
/// Done | Done by…).
struct MacSunSplitButton<MenuItems: View>: View {
    let title: String
    let menuHelp: String
    var showsMenu = true
    let action: () -> Void
    @ViewBuilder var menu: MenuItems

    init(_ title: String, menuHelp: String, showsMenu: Bool = true, action: @escaping () -> Void, @ViewBuilder menu: () -> MenuItems) {
        self.title = title
        self.menuHelp = menuHelp
        self.showsMenu = showsMenu
        self.action = action
        self.menu = menu()
    }

    var body: some View {
        HStack(spacing: 0) {
            Button(action: action) {
                Text(title)
                    .font(.mac(.item))
                    .foregroundStyle(MacPalette.fixedInk)
                    .padding(.horizontal, MacSpace.m)
                    .frame(minHeight: MacSpace.xl)
                    .contentShape(Rectangle())
                    .macHoverLayer(.tile(.rect), pressed: false)
            }
            .buttonStyle(MacPressDim())
            if showsMenu {
                Rectangle().fill(MacPalette.fixedInk.opacity(0.18)).frame(width: 1, height: 18).accessibilityHidden(true)
                Menu { menu } label: {
                    Image(systemName: "chevron.down")
                        .font(.system(size: 10, weight: .bold))
                        .foregroundStyle(MacPalette.fixedInk)
                        .frame(width: 28, height: MacSpace.xl)
                        .contentShape(Rectangle())
                        .macHoverLayer(.tile(.rect), pressed: false)
                }
                .menuStyle(.button)
                .buttonStyle(MacPressDim())
                .menuIndicator(.hidden)
                .fixedSize()
                .help(menuHelp)
                .accessibilityLabel(menuHelp)
            }
        }
        .background(MacPalette.sun, in: Capsule(style: .continuous))
        // Each half deepens on its own under the pointer, inside the one shape.
        .clipShape(Capsule(style: .continuous))
        .fixedSize()
    }
}

/// A button whose own drawing is its label, dimmed while pressed.
struct MacPressDim: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.6 : 1)
    }
}

/// The inspector's close, in the window's toolbar over it: the Mac's inspector symbol, Esc too.
struct MacInspectorClose: View {
    let action: () -> Void

    var body: some View {
        // Closed by hand, the inspector stays shut until something is opened in it (docs/app.md, How things open).
        Button(action: { MacInspectorMemory.shut = true; action() }) { Image(systemName: "sidebar.trailing") }
            .keyboardShortcut(.cancelAction)
            .help("Close (Esc)")
            .accessibilityLabel("Close")
    }
}

/// A "+ Add a note" row at a group's foot: the plus and the words in ink, the whole row clickable, on the rows' text
/// edge and their height.
struct MacAddRow: View {
    let words: String
    let action: () -> Void

    init(_ words: String, action: @escaping () -> Void) {
        self.words = words
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: MacSpace.xs) {
                Image(systemName: "plus").font(.system(size: 12, weight: .medium)).frame(width: 16).accessibilityHidden(true)
                Text(words).macText(.item)
            }
            .foregroundStyle(MacPalette.ink)
            .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover(vertical: -2))
        .containerValue(\.macRow, true)
    }
}

/// A sheet's (or a step's, or the inspector's) scrolling middle: it scrolls to the sheet's edge, the system's own way
/// (macOS 26 softens what runs under the sheet's bar itself); when it all fits, it doesn't bounce.
struct MacSheetScroll<Content: View>: View {
    /// In a popover (or a sheet that takes the height of what it holds): as tall as the content, up to this, then it
    /// scrolls.
    var fitsUpTo: CGFloat?
    /// A modal's own middle (not a card scrolling inside it): once it has scrolled, the modal's head draws a hairline
    /// under itself (`MacModalSheet`).
    var modalMiddle = false
    let content: Content
    @State private var contentHeight: CGFloat = 0
    @Environment(\.macModalScrolled) private var scrolled

    init(fitsUpTo: CGFloat? = nil, modalMiddle: Bool = false, @ViewBuilder content: () -> Content) {
        self.fitsUpTo = fitsUpTo
        self.modalMiddle = modalMiddle
        self.content = content()
    }

    var body: some View {
        ScrollView {
            content.onGeometryChange(for: CGFloat.self) { $0.size.height } action: { contentHeight = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top > 0.5 } action: { _, now in
            if modalMiddle, let scrolled, scrolled.wrappedValue != now { scrolled.wrappedValue = now }
        }
        .frame(height: fitsUpTo.map { min(max(contentHeight, 1), $0) })
    }
}

/// A sheet's measures that aren't every modal's (`MacModal`).
enum MacSheetMetrics {
    /// The tallest a new or edited to-do's or event's middle grows before it scrolls: the sheet takes the height of
    /// what it holds, up to 680 pt with its head and its foot, so there's never a band of empty paper above the foot.
    static var editorScroll: CGFloat { 680 - MacModal.footHeight - MacModal.headHeight }
}

/// A day to choose, the Mac's way: a field showing the day in words ("Saturday, December 5 ⌄") that opens a
/// full-size calendar in a popover, never a raw numeric field or a tiny calendar wedged into the form.
struct MacDayField: View {
    let title: String
    @Binding var date: Date
    var range: ClosedRange<Date>?
    var zone: TimeZone = .current
    @State private var open = false

    init(_ title: String, date: Binding<Date>, in range: ClosedRange<Date>? = nil, zone: TimeZone = .current) {
        self.title = title
        _date = date
        self.range = range
        self.zone = zone
    }

    init(_ title: String, date: Binding<Date>, in range: PartialRangeFrom<Date>, zone: TimeZone = .current) {
        self.init(title, date: date, in: range.lowerBound...Date.distantFuture, zone: zone)
    }

    init(_ title: String, date: Binding<Date>, in range: PartialRangeThrough<Date>, zone: TimeZone = .current) {
        self.init(title, date: date, in: Date.distantPast...range.upperBound, zone: zone)
    }

    private var words: String {
        let f = DateFormatter()
        f.timeZone = zone
        f.setLocalizedDateFormatFromTemplate("EEEEMMMMd")
        return f.string(from: date)
    }

    var body: some View {
        Button { open.toggle() } label: {
            HStack(spacing: MacSpace.xs) {
                Text(words).macText(.item).foregroundStyle(MacPalette.ink).monospacedDigit()
                Image(systemName: "chevron.up.chevron.down").font(.system(size: 9, weight: .semibold)).foregroundStyle(MacPalette.ink2)
            }
            .padding(.leading, 10)
            .padding(.trailing, 8)
            .frame(height: 30)
            // The field's own box, as a menu standing on the paper has (`macMenuBox`).
            .background(RoundedRectangle(cornerRadius: MacFieldBox.radius, style: .continuous).fill(MacPalette.row))
            .overlay(RoundedRectangle(cornerRadius: MacFieldBox.radius, style: .continuous).strokeBorder(MacPalette.ink.opacity(MacFieldBox.edge), lineWidth: 1))
            .contentShape(Rectangle())
        }
        .buttonStyle(.macTileHover(.rounded(MacFieldBox.radius)))
        .fixedSize()
        .accessibilityLabel("\(title): \(words)")
        .popover(isPresented: $open, arrowEdge: .bottom) {
            Group {
                if let range {
                    DatePicker(title, selection: $date, in: range, displayedComponents: .date)
                } else {
                    DatePicker(title, selection: $date, displayedComponents: .date)
                }
            }
            .datePickerStyle(.graphical)
            .labelsHidden()
            .environment(\.timeZone, zone)
            .macChoiceTint()
            .padding(MacSpace.s)
            .macPopoverPaper()
            .onChange(of: date) { _, _ in open = false }
        }
    }
}

/// A form in the Mac's columns: the labels in ink 2, right-aligned in their own column, the controls beside them on
/// one leading edge (System Settings' and Calendar's forms).
struct MacFormLabel: View {
    let words: String
    /// Its column's width, where a form's labels need more than the usual.
    var width: CGFloat
    /// The height of something taller than a line of words that it stands beside (faces, a grid of pictures) in a
    /// row aligned to its top: the label is level with its middle.
    var beside: CGFloat?

    init(_ words: String, width: CGFloat = MacFormLabel.width, beside: CGFloat? = nil) {
        self.words = words
        self.width = width
        self.beside = beside
    }

    var body: some View {
        Text(words)
            .macText(.item)
            .foregroundStyle(MacPalette.ink2)
            .multilineTextAlignment(.trailing)
            .frame(width: width, alignment: .trailing)
            .padding(.top, beside.map { max(0, ($0 - 18) / 2) } ?? 0)
            .gridColumnAlignment(.trailing)
    }

    /// The label column's width.
    static let width: CGFloat = 96
}

/// A quiet action in a line of words ("Change when and why", "Don't know"): ink words, no border, never the system's
/// blue link; the pointing hand over it, and underlined under the pointer (MacHover).
struct MacLinkButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        MacLinkLabel(configuration: configuration)
    }
}

private struct MacLinkLabel: View {
    let configuration: ButtonStyleConfiguration
    @State private var hovering = false

    var body: some View {
        configuration.label
            .font(.mac(.item))
            .foregroundStyle(MacPalette.ink)
            .underline(hovering, color: MacPalette.ink.opacity(0.5))
            .opacity(configuration.isPressed ? 0.6 : 1)
            .contentShape(Rectangle())
            .macLinkPointer()
            .modifier(MacHoverTracking(hovering: $hovering))
    }
}

extension ButtonStyle where Self == MacLinkButtonStyle {
    static var macLink: MacLinkButtonStyle { MacLinkButtonStyle() }
}

extension View {
    /// A button that is a row of a grouped form ("No longer here…", "Delete Paws & Claws…"): its words in ink (in
    /// error red for one that removes for good) on the row's leading edge, never a grey pill.
    func macFormRowButton(destructive: Bool = false) -> some View {
        self
            .buttonStyle(.macRowHover)
            .macText(.item)
            .foregroundStyle(destructive ? MacPalette.error : MacPalette.ink)
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
    }
}

/// Another way to go on, as a row: a symbol in a soft disc, the words, a chevron (never a row of equal buttons).
struct MacOptionRow: View {
    let title: String
    let symbol: String
    let action: () -> Void

    init(_ title: String, symbol: String, action: @escaping () -> Void) {
        self.title = title
        self.symbol = symbol
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: MacSpace.s) {
                Image(systemName: symbol).font(.system(size: 13, weight: .medium)).foregroundStyle(MacPalette.ink2)
                    .frame(width: 28, height: 28)
                    .background(MacPalette.ink.opacity(0.06), in: Circle())
                    .accessibilityHidden(true)
                Text(title).macText(.item).foregroundStyle(MacPalette.ink)
                Spacer(minLength: 0)
                Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3)
            }
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover)
        .macRow(2)
    }
}

/// Whether the person shut the inspector (its toolbar button, or Escape) and hasn't opened anything in it since: at
/// Large it's open from the start on Today, and "stays open or shut as it was left".
enum MacInspectorMemory {
    static let key = "mac.inspector.shut"
    @MainActor static var shut: Bool {
        get { UserDefaults.standard.bool(forKey: key) }
        set { UserDefaults.standard.set(newValue, forKey: key) }
    }

    /// What the inspector shows when it opens with nothing chosen: today's next event that hasn't ended (never a busy
    /// block), else the first thing that needs you.
    static func next(_ rows: [AgendaRows.Row], todos: [DueTodo], today: Day, now: Date = .now) -> MacInspected? {
        for row in rows {
            if case .event(let item, _, _) = row.kind, !item.isBusyOnly, item.startTime?.day == today, item.endsAt.date > now {
                return .event(item.event, occurrence: item.occurrence)
            }
        }
        return todos.first.map { .todo($0.id) }
    }
}

/// The search field in a place's toolbar (Today, the Calendar and Home), at its trailing edge: AppKit's search field
/// in an ordinary toolbar item, its words as the place shows them; Escape or its clear button empties it.
///
/// Not `.searchable`: SwiftUI gives that one toolbar item a fixed identifier (`com.apple.SwiftUI.search`), and on
/// macOS 26 its toolbar update can insert it again while the toolbar still holds it (as places change after a
/// popover, or with the inspector opening and closing at Large). NSToolbar allows no two of it and throws, and the
/// app crashed. An ordinary item has an identifier of its own, so nothing the toolbar does with it can throw.
struct MacSearchField: NSViewRepresentable {
    @Binding var text: String
    let prompt: String
    /// Moves on to put the typing in the field (⌘F); above 0 when it's made, it takes the typing then.
    var focusRequest = 0
    /// Typing in it ended (focus went elsewhere).
    var ended: () -> Void = {}

    func makeCoordinator() -> Coordinator { Coordinator(text: $text, ended: ended) }

    func makeNSView(context: Context) -> NSSearchField {
        let field = NSSearchField()
        field.delegate = context.coordinator
        field.target = context.coordinator
        field.action = #selector(Coordinator.searched(_:))
        field.sendsSearchStringImmediately = true
        field.sendsWholeSearchString = false
        // A field made with a request already standing (opened from its magnifier) takes the typing as it comes.
        return field
    }

    func updateNSView(_ field: NSSearchField, context: Context) {
        context.coordinator.text = $text
        context.coordinator.ended = ended
        if field.stringValue != text { field.stringValue = text }
        if field.placeholderString != prompt {
            field.placeholderString = prompt
            field.setAccessibilityLabel(prompt)
        }
        if context.coordinator.focusRequest != focusRequest {
            context.coordinator.focusRequest = focusRequest
            DispatchQueue.main.async { field.window?.makeFirstResponder(field) }
        }
    }

    final class Coordinator: NSObject, NSSearchFieldDelegate {
        var text: Binding<String>
        var ended: () -> Void
        var focusRequest = 0

        init(text: Binding<String>, ended: @escaping () -> Void) {
            self.text = text
            self.ended = ended
        }

        func controlTextDidChange(_ note: Notification) {
            guard let field = note.object as? NSSearchField else { return }
            if text.wrappedValue != field.stringValue { text.wrappedValue = field.stringValue }
        }

        func controlTextDidEndEditing(_ note: Notification) { ended() }

        /// The clear button and Escape empty the field through its action.
        @objc func searched(_ field: NSSearchField) {
            if text.wrappedValue != field.stringValue { text.wrappedValue = field.stringValue }
        }
    }
}

/// How wide the toolbar's search is: a field of a width, or folded to its magnifier where the toolbar has no room
/// for one (as the system's search folds), opening into a field while it's used.
enum MacSearchWidth: Equatable {
    case field(CGFloat)
    case folded

    /// The field at Large, a narrower one below it where the toolbar is crowded. With the inspector open it folds
    /// to its magnifier (⌘F opens it), so no field straddles the board's edge and the inspector's own buttons.
    static func of(_ tier: MacWidthTier, crowded: Bool = false, inspecting: Bool = false) -> MacSearchWidth {
        if inspecting, tier == .large { return .folded }
        switch tier {
        case .large: return .field(300)
        case .medium: return crowded ? .field(220) : .field(300)
        }
    }
}

/// The toolbar's search, at its trailing edge in a glass of its own, as the system's search sits.
struct MacToolbarSearch: ToolbarContent {
    @Binding var text: String
    let prompt: String
    let width: MacSearchWidth
    var focusRequest = 0

    var body: some ToolbarContent {
        if #available(macOS 26.0, *) {
            ToolbarSpacer(.fixed)
        }
        ToolbarItem(placement: .automatic) {
            MacToolbarSearchItem(text: $text, prompt: prompt, width: width, focusRequest: focusRequest)
        }
    }
}

/// The search in its toolbar item: the field, or folded, the magnifier that opens it (⌘F too); it folds again when
/// the typing moves elsewhere with nothing typed.
private struct MacToolbarSearchItem: View {
    @Binding var text: String
    let prompt: String
    let width: MacSearchWidth
    let focusRequest: Int
    @State private var opened = false
    @State private var openRequest = 0

    var body: some View {
        if case .field(let w) = width {
            field(w, request: focusRequest)
        } else if opened || !text.isEmpty {
            field(160, request: focusRequest + openRequest)
        } else {
            Button { open() } label: { Image(systemName: "magnifyingglass") }
                .help(prompt)
                .accessibilityLabel(prompt)
                .onChange(of: focusRequest) { _, _ in open() }
        }
    }

    /// The household's prompt needs about 260 pt ("Search the Riveras' home"); a narrower field says "Search", so the
    /// placeholder is never sliced mid-letter (the whole prompt stays the field's help).
    static let wholePromptWidth: CGFloat = 260

    private func field(_ w: CGFloat, request: Int) -> some View {
        MacSearchField(text: $text, prompt: w < Self.wholePromptWidth ? "Search" : prompt, focusRequest: request) {
            if text.isEmpty { opened = false }
        }
        .frame(width: w)
        .help(prompt)
    }

    private func open() {
        opened = true
        openRequest += 1
    }
}

extension View {
    /// The place's search in the window's toolbar, after everything else there (a page's own actions too): its items
    /// come from a view laid over the place, whose toolbar items follow the place's own.
    func macToolbarSearch(text: Binding<String>, prompt: String, width: MacSearchWidth, focusRequest: Int = 0) -> some View {
        overlay(alignment: .topLeading) {
            Color.clear
                .frame(width: 0, height: 0)
                .allowsHitTesting(false)
                .toolbar { MacToolbarSearch(text: text, prompt: prompt, width: width, focusRequest: focusRequest) }
        }
    }
}

extension View {
    /// A sheet's form: its sections as the row's white cards on the paper (`MacCardFormStyle`). It runs to the
    /// sheet's sides and scrolls there, and its cards stand on the modal's margin. `scrolls: false` for a short form
    /// in a modal that takes the height of what it holds.
    func macSheetForm(scrolls: Bool = true) -> some View {
        formStyle(MacCardFormStyle(scrolls: scrolls))
    }

    /// Words on a form sheet outside its form (a line over it, a failure): on the modal's margin, so they share the
    /// cards' leading edge.
    func macSheetMargin() -> some View {
        padding(.horizontal, MacModal.margin)
    }
}

/// A radio button's words in a `Picker(.radioGroup)`: its title, and a line under it in ink 2.
struct MacRadioLabel: View {
    let title: String
    var detail: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 1) {
            Text(title).macText(.item).foregroundStyle(MacPalette.ink)
            if let detail { Text(detail).macText(.small).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true) }
        }
    }
}
