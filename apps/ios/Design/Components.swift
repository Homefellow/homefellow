import SwiftUI
import UIKit

// The handful of pieces docs/app.md names, built once from the palette, the type, the surfaces and the motion. A
// screen is made of these and the iPhone's own controls. Each says which section of docs/app.md it follows.

// MARK: Haptics ("What stays the iPhone's own")

/// The two haptics the design uses: success when something is done or added, selection when a tap chooses.
enum Haptics {
    static func success() { UINotificationFeedbackGenerator().notificationOccurred(.success) }
    static func selection() { UISelectionFeedbackGenerator().selectionChanged() }
}

// MARK: The check (section 12)

/// A to-do's round check: a `Toggle` (VoiceOver hears a switch, on or off) in the check's own style. Tapped, it
/// fills in ink. The caller confirms after saving. 44 pt to tap.
struct CheckCircle: View {
    let done: Bool
    /// What it marks done (the to-do's title), for VoiceOver: "Book Biscuit's grooming, switch button, off".
    var label = "Done"
    let action: () -> Void

    var body: some View {
        Toggle(label, isOn: Binding(get: { done }, set: { _ in action() }))
        .toggleStyle(.todoCheck)
        .accessibilityLabel(label)
    }
}

/// The to-do check drawn on the system's toggle: an empty ink circle, filled in ink with a cream tick when on. It
/// grows with the text, up to nearly twice, so it isn't a speck beside large words. Its own button inside a row
/// (borderless), so a tap on it never opens the row.
struct TodoCheckStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View { CheckFace(configuration: configuration) }
}

private struct CheckFace: View {
    let configuration: ToggleStyleConfiguration
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    private var side: CGFloat { 24 * PictureSize.growth(at: typeSize, upTo: 1.8) }

    var body: some View {
        let done = configuration.isOn
        Button { configuration.isOn.toggle() } label: {
            ZStack {
                Circle().strokeBorder(Palette.ink, lineWidth: 1.5)
                if done {
                    // The check fills from its middle as the strike starts (Motion, Done), never in one frame.
                    ZStack {
                        Circle().fill(Palette.ink)
                        Image(systemName: "checkmark").font(.system(size: side * 0.46, weight: .bold)).foregroundStyle(Palette.sheet)
                    }
                    .transition(reduceMotion ? .opacity : .scale(scale: 0.4).combined(with: .opacity))
                }
            }
            .animation(reduceMotion ? Motion.reduced : Motion.settle(0.25), value: done)
            .frame(width: side, height: side)
            .frame(width: max(Space.tapTarget, side + Space.s), height: max(Space.tapTarget, side + Space.s))
            .contentShape(Rectangle())
        }
        .buttonStyle(.borderless)
        .accessibilityValue(done ? "On" : "Off")
        .accessibilityAddTraits(.isToggle)
    }
}

extension ToggleStyle where Self == TodoCheckStyle {
    /// The to-do check: `Toggle("Done", isOn: $done).toggleStyle(.todoCheck)`.
    static var todoCheck: TodoCheckStyle { TodoCheckStyle() }
}

// MARK: A to-do row (section 12)

/// A to-do row: the check, the title in Item, a second line in ink 2 saying when and what for, and the face of
/// whoever's doing it on the right. The row (not the check) opens the to-do.
struct TodoRow: View {
    let title: String
    /// "Due today", "By March 31", "Every 8 weeks, next the week of November 23".
    let line: String?
    /// Whoever's doing it, if someone is.
    var who: (picture: String?, name: String, id: String)?
    var done = false
    var inBoard = false
    var onCheck: (() -> Void)?

    @Environment(\.dynamicTypeSize) private var typeSize
    /// Among an agenda's events: the check sits in the events' rule-and-time column, so a to-do's title starts on
    /// the same edge as theirs.
    @Environment(\.onAgendaGrid) private var onAgendaGrid
    @Environment(\.horizontalSizeClass) private var sizeClass
    @ScaledMetric(relativeTo: .subheadline) private var compactTime: CGFloat = AgendaGrid.compactTime
    @ScaledMetric(relativeTo: .subheadline) private var regularTime: CGFloat = AgendaGrid.regularTime

    var body: some View {
        HStack(alignment: .center, spacing: Space.xs) {
            if let onCheck {
                if onAgendaGrid, !typeSize.isAccessibilitySize {
                    CheckCircle(done: done, label: title, action: onCheck)
                        .frame(width: AgendaGrid.checkColumn(time: sizeClass == .regular ? regularTime : compactTime), alignment: .leading)
                } else {
                    CheckCircle(done: done, label: title, action: onCheck)
                }
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(title).hfText(.item).foregroundStyle(Palette.ink).doneStrike(done)
                    // Every line of the title, at any text size (a list must never cut it to "Pay school…").
                    .fixedSize(horizontal: false, vertical: true)
                if let line { Text(line).hfText(.body).foregroundStyle(Palette.ink2) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let who, !typeSize.isAccessibilitySize {
                PictureView(picture: who.picture, name: who.name, id: who.id, size: .row)
            }
        }
        .opacity(done ? 0.5 : 1)
        .padding(.vertical, inBoard ? 2 : Space.xs)
        .frame(minHeight: Space.tapTarget)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

/// The agenda's one grid: an event's person rule (3 pt), 12 pt, its time column, 12 pt, then the title; a to-do's
/// check sits in the rule-and-time columns and its title starts on the events' title edge.
enum AgendaGrid {
    /// The time column, wide enough for "10 to 11 am" on a phone and "4:30 to 5:15 pm" on one line where there's room.
    static let compactTime: CGFloat = 92
    static let regularTime: CGFloat = 132
    /// The to-do's check column: everything before an event's title, less the row's own 8 pt gap. Checked in
    /// Tests/PolishLayoutTests.swift.
    static func checkColumn(time: CGFloat) -> CGFloat { 3 + Space.s + time + Space.s - Space.xs }
}

extension EnvironmentValues {
    /// A to-do row among an agenda's events (AgendaGrid).
    @Entry var onAgendaGrid = false
}

// MARK: An event row (section 8)

/// A calendar's 3 pt rule beside its events, in its own colour; Homefellow's own events have a gold rule.
struct CalendarRule: View {
    let colour: Color
    var body: some View {
        RoundedRectangle(cornerRadius: 1.5).fill(colour).frame(width: 3).accessibilityHidden(true)
    }
}

/// The rule beside an event on Today, a day and the week: in the colour of each person it's for, side by side;
/// for no one, ink 3. The calendar's own colour stays in the event's sheet.
struct PersonRule: View {
    let colours: [Color]
    var body: some View {
        VStack(spacing: 1) {
            if colours.isEmpty {
                RoundedRectangle(cornerRadius: 1.5).fill(Palette.ink3)
            } else {
                ForEach(Array(colours.enumerated()), id: \.offset) { _, c in
                    RoundedRectangle(cornerRadius: 1.5).fill(c)
                }
            }
        }
        .frame(width: 3)
        .accessibilityHidden(true)
    }
}

/// A star in the sun: a chore's, a child's count, a goal's track. Empty, it's an ink 3 outline.
struct StarMark: View {
    var filled = true
    var size: CGFloat = 14
    var body: some View {
        Image(systemName: filled ? "star.fill" : "star")
            .font(.system(size: size, weight: .semibold))
            .foregroundStyle(filled ? SunUse.stars.colour : Palette.ink3)
            .accessibilityHidden(true)
    }
}

/// A calendar's colour as a dot: under a day, beside a calendar's name.
struct CalendarDot: View {
    let colour: Color
    var size: CGFloat = 8
    var body: some View { Circle().fill(colour).frame(width: size, height: size).accessibilityHidden(true) }
}

/// An event row: the time in a 72 pt column ("9:00 am", "All day", "5 to 6 pm"), a 3 pt rule in its calendar's
/// colour, the title, and a second line with who it's for and the place. Homefellow's own events (kept in
/// Homefellow, birthdays) have a gold rule and a pale ground behind the title. At the largest text sizes the time
/// sits above the title.
struct EventRow: View {
    /// "9:00 am", "All day", "5 to 6 pm".
    let time: String
    /// The title, or "Jo is busy" for a busy-only calendar.
    let title: String
    /// Who it's for, as faces and names.
    var forWhom: [(picture: String?, name: String, id: String)] = []
    var place: String?
    /// The calendar's colour; nil for Homefellow's own.
    var calendarColour: Color?
    /// When set, draws `PersonRule` beside the event (person colours) instead of `CalendarRule`.
    var personColours: [Color]? = nil

    @Environment(\.dynamicTypeSize) private var typeSize
    private var isHomefellows: Bool { calendarColour == nil }

    var body: some View {
        let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xxs)) : AnyLayout(HStackLayout(alignment: .top, spacing: Space.s))
        HStack(alignment: .top, spacing: Space.s) {
            if let personColours {
                PersonRule(colours: personColours)
            } else {
                CalendarRule(colour: calendarColour ?? Palette.gold)
            }
            layout {
                TimeText(time, width: typeSize.isAccessibilitySize ? nil : 72)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title)
                        .hfText(.item)
                        .foregroundStyle(Palette.ink)
                        .padding(.horizontal, isHomefellows ? Space.xxs : 0)
                        .background(isHomefellows ? SunUse.homefellowEvent.colour : .clear, in: RoundedRectangle(cornerRadius: 4))
                    if !forWhom.isEmpty || place != nil {
                        HStack(spacing: Space.xxs) {
                            ForEach(forWhom, id: \.id) { w in
                                PictureView(picture: w.picture, name: w.name, id: w.id, size: .event)
                            }
                            Text(secondLine).hfText(.body).foregroundStyle(Palette.ink2)
                        }
                    }
                }
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.vertical, Space.xs)
        .frame(minHeight: Space.tapTarget)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }

    private var secondLine: String {
        let names = ListFormatter.localizedString(byJoining: forWhom.map(\.name))
        return [names.isEmpty ? nil : names, place].compactMap { $0 }.joined(separator: " · ")
    }
}

// MARK: A time, kept whole (section 8)

/// A time in Body ink 2 with tabular figures (it stands in a column), never shrunk (docs/app.md, Type: a time in a
/// column keeps its size): in a column of `width` one too long for it ("4:30 to 5:15 pm") breaks after its "to",
/// never inside a time; with no width it takes what it needs on one line.
struct TimeText: View {
    let text: String
    var width: CGFloat?

    init(_ text: String, width: CGFloat? = nil) {
        self.text = TodayWords.unbroken(text)
        self.width = width
    }

    var body: some View {
        Text(text)
            .hfText(.body)
            .foregroundStyle(Palette.ink2)
            .tabularFigures()
            .lineLimit(width == nil ? 1 : nil)
            .fixedSize(horizontal: width == nil, vertical: true)
            .frame(width: width, alignment: .leading)
    }
}

// MARK: The family's portraits (section 14)

/// Home's row of portraits: one row scrolling sideways, or at the largest text sizes two across, wrapping, so
/// no name is cut off. `trailing` is the last circle (Add).
struct PortraitRow<Trailing: View>: View {
    let people: [EntitySummary]
    let open: (RowID) -> Void
    /// The portraits' size: the phone's 64 pt; a large screen's board stands them larger (84 pt), spread across.
    var size: PictureSize = .portrait
    @ViewBuilder var trailing: Trailing
    @Environment(\.dynamicTypeSize) private var typeSize
    /// Its own width, updated from layout geometry: on an iPad it's the readable column's, not the screen's.
    @State private var width: CGFloat = 390

    var body: some View {
        if typeSize.isAccessibilitySize {
            LazyVGrid(columns: [GridItem(.flexible(), alignment: .top), GridItem(.flexible(), alignment: .top)], spacing: Space.s) {
                portraits
                trailing
            }
            .padding(.horizontal, Space.margin)
        } else if size != .portrait {
            // On a board: larger portraits spread across the sheet in equal shares (up to 132 pt each) while they fit,
            // the row scrolling only when the family outgrows the width.
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .top, spacing: 0) {
                    Group {
                        portraits
                        trailing
                    }
                    .frame(minWidth: size.rawValue + Space.m, maxWidth: 132)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, Space.margin - Space.xs)
                scrolling
            }
        } else {
            scrolling
        }
    }

    private var scrolling: some View {
        Group {
            // Whole portraits only: as many as fit across, each in an equal share, and the row snaps from one
            // portrait to the next, so no name is cut at the trailing edge.
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: Space.s) {
                    Group {
                        portraits
                        trailing
                    }
                    .containerRelativeFrame(.horizontal, count: Self.across(width: width), spacing: Space.s)
                }
                .scrollTargetLayout()
            }
            .contentMargins(.horizontal, Space.margin, for: .scrollContent)
            .scrollTargetBehavior(.viewAligned)
            .scrollClipDisabled()
            // The next portrait beyond the margin fades out at the screen's edge rather than showing as a sliver of
            // a cut ring (the row still scrolls to it).
            .mask {
                LinearGradient(stops: [.init(color: .black, location: 0), .init(color: .black, location: max(0, 1 - Space.margin / max(width, 1))),
                                       .init(color: .clear, location: 1)], startPoint: .leading, endPoint: .trailing)
                    .padding(.vertical, -Space.xxl)
            }
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
        }
    }

    /// How many whole portraits (72 pt each, 12 pt apart) fit across a screen inside its margins.
    static func across(width: CGFloat) -> Int {
        max(1, Int((width - 2 * Space.margin + Space.s) / (72 + Space.s)))
    }

    private var portraits: some View {
        ForEach(people) { e in
            Button { open(e.id) } label: { Portrait(picture: e.picture, name: e.name, id: e.id, size: size, colour: e.colour) }
                .buttonStyle(.padRow)
        }
    }
}

// MARK: A portrait (section 14)

/// One of the family standing on Home's painting: a 64 pt portrait in a ring of the sheet's colour, the name
/// under it in Small.
struct Portrait: View {
    let picture: String?
    let name: String
    let id: String
    var size: PictureSize = .portrait
    var colour: String? = nil
    @Environment(\.dynamicTypeSize) private var typeSize

    /// The text size a portrait's picture grows by: its own up to extra large, extra large beyond.
    static func pictureTypeSize(_ typeSize: DynamicTypeSize) -> DynamicTypeSize {
        typeSize.isAccessibilitySize ? .xLarge : typeSize
    }

    var body: some View {
        VStack(spacing: Space.xxs) {
            // At accessibility sizes the name carries the size and the picture stays as at extra large, so a full
            // family still leaves what comes next in view under it.
            PictureView(picture: picture, name: name, id: id, size: size)
                .environment(\.dynamicTypeSize, Self.pictureTypeSize(typeSize))
                .padding(3)
                .overlay(Circle().strokeBorder(Palette.person(colour), lineWidth: 2.5))
            Text(name).hfText(.small).foregroundStyle(Palette.ink).lineLimit(typeSize.isAccessibilitySize ? nil : 2).multilineTextAlignment(.center)
        }
        .frame(minWidth: 72)
        .accessibilityElement(children: .combine)
    }
}

// MARK: An offer in What needs you (section 8)

/// An offer row in What needs you ("Connect your calendars", **Connect**): the words and their own button.
struct OfferRow: View {
    let text: String
    let button: String
    let action: () -> Void

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: Space.s) {
                Text(text).hfText(.item).foregroundStyle(Palette.ink).frame(maxWidth: .infinity, alignment: .leading)
                Button(button, action: action).borderedCapsule()
            }
            VStack(alignment: .leading, spacing: Space.xs) {
                Text(text).hfText(.item).foregroundStyle(Palette.ink)
                Button(button, action: action).borderedCapsule()
            }
        }
        .padding(.vertical, Space.xs)
        .frame(minHeight: Space.tapTarget)
    }
}

// MARK: The note at the foot (sections 11, 12, 15)

/// A short note at the foot above the tab bar, with Undo: "Added to Thursday", "Done", "Moved to No longer here".
struct UndoNote: Equatable, Identifiable {
    let id = UUID()
    /// The words, using the button's word: "Added to Thursday".
    let text: String
    /// What Undo does; nil for a note with no Undo.
    var undo: (@MainActor () async -> Void)?
    /// A second button that goes where the change can be seen ("See it under No longer here"), if any.
    var go: (label: String, run: @MainActor () -> Void)?
    /// Where the words themselves lead ("Riverside Vets is Biscuit's vet." opens Riverside Vets' page), if anywhere:
    /// the words are then a link, with a chevron.
    var open: (@MainActor () -> Void)?

    static func == (a: UndoNote, b: UndoNote) -> Bool { a.id == b.id }
}

/// Extra space for a fixed footer immediately above the phone's tabs.
struct NoteFooterHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

/// Shows an `UndoNote` at the foot for eight seconds. On an iPad it stands in the content column itself (each place's
/// column hosts it, App/WideShell.swift), so wherever the system puts its sidebar, shown, hidden or over the content,
/// the note keeps to what's beside it by the 16 pt margin; an inspector lying over the column is kept clear by
/// `trailing` (ipad-012).
struct UndoNoteHost: ViewModifier {
    /// The tab bar's height and 12 pt.
    static let aboveTabBar: CGFloat = 62 + Space.s
    @State private var footerHeight: CGFloat = 0
    @Binding var note: UndoNote?
    /// Whether this host shows the note: only one host shows it at a time.
    var shown = true
    /// Room kept at the trailing edge, where an inspector lies over the column.
    var trailing: CGFloat = 0
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.horizontalSizeClass) private var sizeClass

    func body(content: Content) -> some View {
        content.onPreferenceChange(NoteFooterHeight.self) { footerHeight = $0 }.overlay(alignment: .bottom) {
            if shown, let current = note {
                // Words wrap at word boundaries; at accessibility sizes, or with a second button, the buttons sit
                // under them.
                let stacked = typeSize.isAccessibilitySize || current.go != nil
                let layout = stacked ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xxs)) : AnyLayout(HStackLayout(spacing: Space.m))
                layout {
                    words(current)
                        .frame(maxWidth: stacked ? .infinity : nil, alignment: .leading)
                    if !stacked { Spacer(minLength: 0) }
                    let actions = typeSize.isAccessibilitySize
                        ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xxs))
                        : AnyLayout(HStackLayout(spacing: Space.s))
                    actions {
                        if let go = current.go {
                            Button(go.label) {
                                note = nil
                                go.run()
                            }
                            .borderedCapsule()
                        }
                        if let undo = current.undo {
                            Button("Undo") {
                                note = nil
                                Task { await undo() }
                            }
                            .borderedCapsule()
                        }
                    }
                }
                .padding(.horizontal, Space.margin)
                .padding(.vertical, Space.xs)
                // On the row's own ground under the glass, so the cards it passes over never read through its words
                // (ipad-007, iphone-015).
                .background(Palette.row.opacity(0.92), in: stacked ? AnyShape(RoundedRectangle(cornerRadius: 24, style: .continuous)) : AnyShape(Capsule()))
                .glassSurface(in: stacked ? AnyShape(RoundedRectangle(cornerRadius: 24, style: .continuous)) : AnyShape(Capsule()))
                // Only the note absorbs taps. Its outside padding sits over the live tab bar.
                .contentShape(Rectangle())
                .onTapGesture {}
                .frame(maxWidth: sizeClass == .regular ? Readable.widest - 2 * Space.m : .infinity)
                .padding(.horizontal, Space.m)
                .padding(.trailing, trailing)
                // On iPhone, clear of the floating bottom tab bar; on iPad, tabs sit at the top so sit neatly above the bottom edge.
                .padding(.bottom, sizeClass == .regular ? Space.l : UndoNoteHost.aboveTabBar + footerHeight)
                .transition(.opacity)
                .task(id: current.id) {
                    // Eight seconds; with VoiceOver, long enough to reach Undo.
                    try? await Task.sleep(for: .seconds(UIAccessibility.isVoiceOverRunning ? 20 : 8))
                    // Rebuilt (the screen behind re-read): this timer is cancelled, and the new one carries on.
                    guard !Task.isCancelled else { return }
                    if note?.id == current.id { note = nil }
                }
            }
        }
        .animation(Motion.or(Motion.rowFades, reduce: reduceMotion), value: note)
    }

    /// The note's words; where they lead somewhere, a link to it, with a chevron after the last word.
    @ViewBuilder private func words(_ current: UndoNote) -> some View {
        if let open = current.open {
            Button {
                note = nil
                open()
            } label: {
                (Text(current.text) + Text("\u{00A0}") + Text(Image(systemName: "chevron.forward")).font(.footnote.weight(.semibold)))
                    .hfText(.item).foregroundStyle(Palette.ink)
                    .multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.padRow)
            .accessibilityLabel(current.text)
            .accessibilityHint("Opens where it went")
        } else {
            Text(current.text).hfText(.item).foregroundStyle(Palette.ink)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

extension View {
    /// Hosts the note at the foot: set the binding to show one for eight seconds (twenty with VoiceOver). `shown` false
    /// leaves it to another host; `trailing` keeps it clear of an inspector over the column.
    func undoNote(_ note: Binding<UndoNote?>, shown: Bool = true, trailing: CGFloat = 0) -> some View {
        modifier(UndoNoteHost(note: note, shown: shown, trailing: trailing))
    }
}

// MARK: Lines that stand in for content (section 21)

/// "Not connected. Your changes will go out when you're back." One line in Small ink 2 at the top of the sheet on
/// Today and Home, with `wifi.slash`. Never red.
struct NotConnectedLine: View {
    var body: some View {
        Label {
            Text("Not connected. Your changes will go out when you're back.")
        } icon: {
            Image(systemName: "wifi.slash")
        }
        .hfText(.small)
        .foregroundStyle(Palette.ink2)
    }
}

/// Calm inline advisory for version skew (`status.held > 0`), mailbox upgrade required, maintenance pause, or
/// advisory household-gone notice. Never blocks local reading or deletes local data.
struct VersionSkewLine: View {
    let text: String
    var body: some View {
        Label {
            Text(text)
        } icon: {
            Image(systemName: "arrow.down.circle")
        }
        .hfText(.small)
        .foregroundStyle(Palette.ink2)
    }
}

/// The empty line of a day or a list, in Lead: "Nothing on Thursday.", "Nothing needs you today."
struct EmptyLine: View {
    let text: String
    var body: some View {
        Text(text).hfText(.lead).foregroundStyle(Palette.ink).frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A place with nothing in it yet (the address book, Photos): the system's `ContentUnavailableView`, its symbol in
/// ink 3, its one line in Lead and the one way to start under it, said once (in the detail on a large screen, never
/// also in the column).
struct EmptyPlace<Actions: View>: View {
    let symbol: String
    let words: String
    @ViewBuilder var actions: Actions

    var body: some View {
        ContentUnavailableView {
            Label {
                // On the words themselves, so the view's own title font doesn't take them back to the system's.
                Text(words).font(.hf(.lead)).foregroundStyle(Palette.ink)
            } icon: {
                Image(systemName: symbol).foregroundStyle(Palette.ink3)
            }
        } actions: {
            // A clear step from the line to its actions: with no description the system packs them tight under it.
            actions
                .padding(.top, Space.m)
        }
    }
}

/// A line that failed and needs the person: in error red, and only for that.
struct FailedLine: View {
    let text: String
    var body: some View { Text(text).hfText(.body).foregroundStyle(Palette.error) }
}
