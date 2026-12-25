import SwiftUI

// The pieces Today, a day, All to-dos and the sheets share: an agenda row, a to-do row with its swipes and long
// press, the moment a done row holds before the list closes over it, the week strip, and the "Who's it for?" picker.

// MARK: An event row (section 8)

/// An event row: the time in a 72 pt column, a 3 pt rule in its calendar's colour (gold for Homefellow's own, with
/// a pale ground behind the title), the title (or "Jo is busy"), and a second line with who it's for and the place.
/// Something that runs over several days says until when. At the largest text sizes the time sits above the title.
struct AgendaEventRow: View {
    /// Prefer the people's colours, then the busy owner, imported calendar or Homefellow gold.
    static func ruleColours(_ item: AgendaItem) -> [Color] {
        let people = item.forWhom.compactMap { $0.colour }.map(Palette.person)
        if !people.isEmpty { return people }
        if let owner = item.calendar?.busyOwner?.colour ?? item.calendar?.whose?.colour, item.calendar?.busyOnly == true { return [Palette.person(owner)] }
        if let colour = item.calendar?.colour { return [Palette.calendar(colour)] }
        return item.isHomefellows ? [Palette.gold] : []
    }

    let item: AgendaItem
    /// The day the row is under, for "Until 1 am".
    let day: Day
    /// Whether to show the first line of the calendar's notes (a day's page).
    var showsNotes = false
    /// Its words, worked out when the agenda's rows were (else here, from the store's faces).
    let words: EventWords
    @Environment(\.dynamicTypeSize) private var typeSize
    /// Wide enough for "10 to 11 am" on one line on a phone, "4:30 to 5:15 pm" where there's room; a longer range
    /// wraps between its times.
    @ScaledMetric(relativeTo: .subheadline) private var compactTime: CGFloat = AgendaGrid.compactTime
    @ScaledMetric(relativeTo: .subheadline) private var regularTime: CGFloat = AgendaGrid.regularTime
    @Environment(\.horizontalSizeClass) private var sizeClass
    private var timeWidth: CGFloat { sizeClass == .regular ? regularTime : compactTime }
    private var model: TodayModel { .shared }

    init(item: AgendaItem, day: Day, showsNotes: Bool = false, words: EventWords) {
        self.item = item
        self.day = day
        self.showsNotes = showsNotes
        self.words = words
    }

    var body: some View {
        let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.xxs)) : AnyLayout(HStackLayout(alignment: .top, spacing: Space.s))
        let flash = model.flashToken(item.event)
        HStack(alignment: .top, spacing: Space.s) {
            // Who it's for, in their colours (a busy-only one in its owner's); the calendar's own colour is on its sheet.
            PersonRule(colours: AgendaEventRow.ruleColours(item))
            layout {
                // Never cut or shrunk: it wraps between its two times, and the row grows.
                Text(words.column)
                    .hfText(.body)
                    .tabularFigures()
                    .foregroundStyle(Palette.ink2)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(width: typeSize.isAccessibilitySize ? nil : timeWidth, alignment: .leading)
                VStack(alignment: .leading, spacing: 2) {
                    Text(words.title)
                        .hfText(.item)
                        .foregroundStyle(Palette.ink)
                        .padding(.horizontal, item.isHomefellows ? Space.xxs : 0)
                        .background(item.isHomefellows ? Palette.sunPale : .clear, in: RoundedRectangle(cornerRadius: 4))
                        .addedFlash(trigger: flash)
                    // On a day's page: the first line of the calendar's own notes.
                    if showsNotes, let first = words.notesFirstLine {
                        Text(first).hfText(.body).foregroundStyle(Palette.ink2).lineLimit(1)
                    }
                    if let until = words.until {
                        Text(until).hfText(.body).foregroundStyle(Palette.ink2)
                    }
                    if let second = words.secondLine {
                        HStack(alignment: .firstTextBaseline, spacing: Space.xxs) {
                            if !typeSize.isAccessibilitySize {
                                ForEach(words.faces, id: \.id) { w in
                                    PictureView(picture: w.picture, name: w.name, id: w.id, size: .event).alignmentGuide(.firstTextBaseline) { $0[VerticalAlignment.center] + 5 }
                                }
                            }
                            Text(second).hfText(.body).foregroundStyle(Palette.ink2)
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(.vertical, Space.xs)
        .frame(minHeight: Space.tapTarget)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
    }

}

// MARK: Done, held for a moment (Motion, "Done")

/// A done row strikes, dims, holds where it was, then the list closes over it, even though the core's list no
/// longer has it. With Reduce Motion it is struck, held, and goes without sliding.
@MainActor
@Observable
final class DoneHolding {
    /// Each held row, where it was, which list it was in (so it holds there and nowhere else), and whether it stays
    /// struck through after the hold (Today's lists keep it until the day ends or Today is left).
    private(set) var held: [(todo: DueTodo, index: Int, list: String, keep: Bool, token: UUID)] = []

    // Undo and a failed save remove the strike. The check, its action and the list must agree
    // immediately, even when the core has already put the same id back in the open rows.
    func isHeld(_ id: RowID) -> Bool {
        held.contains { $0.todo.id == id && TodayModel.shared.struck.contains(id) }
    }

    func holds(inListsStarting prefix: String) -> Bool {
        held.contains { $0.list.hasPrefix(prefix) && TodayModel.shared.struck.contains($0.todo.id) }
    }

    func list(_ now: [DueTodo], key: String) -> [DueTodo] {
        let struck = TodayModel.shared.struck
        return Holding.merge(now, held: held.filter { $0.list == key && struck.contains($0.todo.id) }
            .map { ($0.todo, $0.index) })
    }

    /// Lets one row go (it was un-ticked from its struck circle).
    func release(_ id: RowID) {
        if isHeld(id) { TodayModel.shared.struck.remove(id) }
        held.removeAll { $0.todo.id == id }
        fading.remove(id)
    }

    /// Lets every kept row go: Today was left, or the day ended.
    func releaseKept() {
        for row in held where row.keep { release(row.todo.id) }
    }

    /// Rows fading out with Reduce Motion, before they go without sliding.
    private(set) var fading: Set<RowID> = []

    func isFading(_ id: RowID) -> Bool { fading.contains(id) && isHeld(id) }

    /// Holds `t` where it is in `shown` (the list `key`), runs the save, and lets it go after the strike and the hold:
    /// the list closes over it (0.55 s); with Reduce Motion the row fades out in 0.2 s and goes without sliding.
    func done(_ t: DueTodo, in shown: [DueTodo], key: String, keep: Bool = false, reduceMotion: Bool, save: @escaping @MainActor () async -> Void) {
        guard !isHeld(t.id) else { return }
        // A second tick just after Undo gets its own hold. The first timer must leave it alone.
        let token = UUID()
        held.removeAll { $0.todo.id == t.id }
        fading.remove(t.id)
        TodayModel.shared.struck.insert(t.id)
        held.append((t, shown.firstIndex { $0.id == t.id } ?? 0, key, keep, token))
        Task { @MainActor in
            await save()
            guard !keep else { return }
            try? await Task.sleep(for: .seconds(DoneTiming.beforeClose(reduceMotion: reduceMotion)))
            guard held.contains(where: { $0.token == token }) else { return }
            if reduceMotion {
                withAnimation(Motion.reduced) { _ = fading.insert(t.id) }
                try? await Task.sleep(for: .seconds(0.2))
                guard held.contains(where: { $0.token == token }) else { return }
                var still = Transaction()
                still.disablesAnimations = true
                withTransaction(still) {
                    release(t.id)
                }
            } else {
                withAnimation(Motion.doneClose) {
                    release(t.id)
                }
            }
        }
    }
}

/// How long a done row stands struck before it goes: the strike (0.45 s, or the 0.2 s fade with Reduce Motion), then
/// the hold.
enum DoneTiming {
    static func beforeClose(reduceMotion: Bool) -> Double { (reduceMotion ? 0.2 : 0.45) + Motion.doneHold }
}

// MARK: A to-do row with its actions (section 12)

/// A to-do row in a list: the check marks it done; the rest opens it. Swipe right: Done. Swipe left: Skip this time
/// (repeating ones) and Not needed. Long press: Done, Done by someone else, Skip this time, Not needed, Edit. On a
/// child's device: the row only, no check, no swipes.
struct TodoListRow: View {
    let todo: DueTodo
    let holding: DoneHolding
    /// The list the row is in, and its name, for where it holds; whether a done row stays struck in it.
    let shown: [DueTodo]
    let key: String
    var keep = false
    /// How a tap opens the to-do: the list row's own button (the whole row highlights), a button on a board's panel,
    /// or nothing of its own where the list's selection opens it (All to-dos beside the inspector).
    var opening = TodoRowOpening.listRow
    var compact = false
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var confirmStop = false
    private var model: TodayModel { .shared }

    var body: some View {
        let struck = holding.isHeld(todo.id)
        let child = store.cannotChange
        let row = TodoRow(title: todo.title, line: compact ? nil : model.line(todo, today: store.today), who: store.face(todo.who), done: struck,
                          inBoard: opening == .board, onCheck: child ? nil : { markDone(by: nil) })
            // Every line of the title shows, at any text size.
            .fixedSize(horizontal: false, vertical: true)
            .animation(Motion.or(Motion.doneStrike, reduce: reduceMotion), value: struck)
            // With Reduce Motion a done row fades out before it goes, never sliding (DoneHolding).
            .opacity(holding.isFading(todo.id) ? 0 : 1)
            .addedFlash(trigger: model.flashToken(todo.id))
        Group {
            switch opening {
            case .listRow: Button { router.present(.todo(todo.id)) } label: { row }
            case .board: Button { router.present(.todo(todo.id)) } label: { row }.buttonStyle(.padRow)
            case .bySelection: row
            }
        }
            .swipeActions(edge: .leading, allowsFullSwipe: true) {
                if !child { Button("Done", systemImage: "checkmark") { markDone(by: nil) }.tint(Palette.ink) }
            }
            .swipeActions(edge: .trailing, allowsFullSwipe: false) {
                if !child {
                    Button("Not needed", systemImage: "xmark") { notNeeded() }.tint(Palette.ink2)
                    if todo.repeats { Button("Skip this time", systemImage: "arrow.uturn.forward") { skip() }.tint(Palette.ink) }
                }
            }
            .contextMenu {
                if !child {
                    Button("Done", systemImage: "checkmark") { markDone(by: nil) }
                    DoneByMenu { markDone(by: $0) }
                    if todo.repeats { Button("Skip this time", systemImage: "arrow.uturn.forward") { skip() } }
                    Button("Not needed", systemImage: "xmark") { notNeeded() }
                    Button("Edit", systemImage: "pencil") { router.present(.todo(todo.id)) }
                }
            }
            .confirmationDialog(StopWords.question(todo.title), isPresented: $confirmStop, titleVisibility: .visible) {
                Button("Stop it", role: .destructive) { Task { await model.notNeeded(todo, store: store, router: router) } }
                Button("Cancel", role: .cancel) {}
            }
    }

    private func markDone(by: RowID?) {
        // A struck row's circle takes the tick back, as in Done lately.
        if holding.isHeld(todo.id) {
            Haptics.selection()
            withAnimation(Motion.or(Motion.doneStrike, reduce: reduceMotion)) { holding.release(todo.id) }
            Task { await model.untick(todo.id, store: store, router: router) }
            return
        }
        holding.done(todo, in: shown, key: key, keep: keep, reduceMotion: reduceMotion) {
            if !(await model.done(todo, by: by, store: store, router: router)) { holding.release(todo.id) }
        }
    }

    private func skip() { Task { await model.skip(todo, store: store, router: router) } }

    private func notNeeded() {
        if todo.repeats { confirmStop = true } else { Task { await model.notNeeded(todo, store: store, router: router) } }
    }
}

/// How a to-do row opens its to-do (`TodoListRow.opening`).
enum TodoRowOpening {
    /// The list row's own button: the whole row highlights as it's pressed, and takes the iPad's pointer.
    case listRow
    /// A button on a board's panel (drawn content, not a list's row).
    case board
    /// None of its own: the list's selection opens it.
    case bySelection
}

/// Done on someone's behalf: "Done by Jo", for everyone who lives here, the phone's own person first.
struct DoneByMenu: View {
    let action: (RowID) -> Void
    @Environment(HomeStore.self) private var store

    var body: some View {
        // Everyone in the household, the person holding the phone first.
        Menu("Done by", systemImage: "person.crop.circle.badge.checkmark") {
            ForEach(DoneLine.people(store.lists.people, me: store.me)) { p in Button(p.name) { action(p.id) } }
        }
    }
}

// MARK: The week strip (section 8, Agenda)

/// Seven days, each a letter and its date ("T 24"), today in an ink circle, the chosen day on a light wash, and up to
/// three dots in its calendars' colours. Swiping moves a week; a tap chooses a day; a long press opens it.
struct WeekStrip: View {
    let days: [Day]
    let today: Day
    let chosen: Day?
    /// Up to three colours a day's events are in.
    let dots: (Day) -> [Color]
    let choose: (Day) -> Void
    let open: (Day) -> Void
    let moveWeek: (Int) -> Void

    var body: some View {
        HStack(spacing: 0) {
            ForEach(days, id: \.self) { d in
                let isToday = d == today
                Button { Haptics.selection(); choose(d) } label: {
                VStack(spacing: Space.xxs) {
                    Text(TodayWords.stripLetter(d)).hfText(.small).foregroundStyle(Palette.ink2)
                    Text("\(d.day)")
                        .hfText(.small)
                        .tabularFigures()
                        .lineLimit(1)
                        .fixedSize()
                        .foregroundStyle(isToday ? Palette.sheet : Palette.ink)
                        .padding(Space.xxs)
                        .frame(minWidth: 32, minHeight: 32)
                        .background(Circle().fill(isToday ? Palette.ink : .clear))
                        // The chosen day: a hairline circle, the today circle's size.
                        .overlay(Circle().strokeBorder(d == chosen && !isToday ? Palette.ink.opacity(0.45) : .clear, lineWidth: 1))
                    HStack(spacing: 3) {
                        ForEach(Array(dots(d).prefix(3).enumerated()), id: \.offset) { _, c in CalendarDot(colour: c, size: 5) }
                    }
                    .frame(height: 5)
                }
                .padding(.vertical, Space.xxs)
                .frame(maxWidth: .infinity, minHeight: Space.tapTarget)
                .contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
                .simultaneousGesture(LongPressGesture().onEnded { _ in open(d) })
                .accessibilityLabel(d == today ? "Today, \(TodayWords.longDay(d))" : TodayWords.longDay(d))
                .accessibilityAddTraits(d == chosen ? .isSelected : [])
                .accessibilityAction(named: "Open the day") { open(d) }
            }
        }
        // Seven days across can't hold their dates past the first accessibility size: the strip stops growing there.
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .gesture(DragGesture(minimumDistance: 24).onEnded { g in
            guard abs(g.translation.width) > abs(g.translation.height), abs(g.translation.width) > 40 else { return }
            moveWeek(g.translation.width < 0 ? 1 : -1)
        })
        .accessibilityElement(children: .contain)
        .accessibilityAction(named: "Next week") { moveWeek(1) }
        .accessibilityAction(named: "Previous week") { moveWeek(-1) }
    }
}

// MARK: Who's it for? (section 10's picker; also New to-do's "What's it about?")

/// The household's people and animals as 44 pt portraits in a grid, then the cars, things at home and those who
/// help as rows, each with a check when chosen. Taps choose with the selection haptic; Done at the top right.
struct ForWhomPicker: View {
    let title: String
    let chosen: Set<RowID>
    let done: (Set<RowID>) -> Void
    /// Wide enough for a name under its face at the text size in use ("Jonah" never broken).
    @ScaledMetric(relativeTo: .footnote) private var faceColumn: CGFloat = 76
    @State private var picked: Set<RowID> = []
    @Environment(HomeStore.self) private var store
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List {
                let faces = store.lists.people + store.lists.animals
                if !faces.isEmpty {
                    Section {
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: faceColumn), spacing: Space.s)], alignment: .leading, spacing: Space.m) {
                            ForEach(faces) { e in face(e) }
                        }
                        .padding(.vertical, Space.xs)
                    }
                    .listRowBackground(Palette.row)
                }
                let things = store.lists.vehicles + store.lists.appliances + store.lists.providers
                if !things.isEmpty {
                    Section {
                        ForEach(things) { e in thing(e) }
                    }
                }
            }
            .paperList()
            .navigationTitle(title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { done(picked); dismiss() }
                }
            }
        }
        .onAppear { picked = chosen }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }

    private func face(_ e: EntitySummary) -> some View {
        let on = picked.contains(e.id)
        return Button {
            toggle(e.id)
        } label: {
            VStack(spacing: Space.xxs) {
                PictureView(picture: e.picture, name: e.name, id: e.id, size: .picker)
                    .padding(3)
                    .overlay(Circle().strokeBorder(on ? Palette.ink : .clear, lineWidth: 2))
                    .overlay(alignment: .bottomTrailing) {
                        if on {
                            Image(systemName: "checkmark.circle.fill").symbolRenderingMode(.palette)
                                .foregroundStyle(Palette.sheet, Palette.ink).font(.system(size: 18))
                        }
                    }
                // Breaks between words only; a word too long for its column is drawn a little smaller, never split.
                Text(e.name).hfText(.small).foregroundStyle(Palette.ink).lineLimit(2).multilineTextAlignment(.center)
                    .minimumScaleFactor(0.8)
            }
            .frame(minWidth: Space.tapTarget, minHeight: Space.tapTarget)
        }
        .buttonStyle(.padRow)
        .accessibilityLabel(e.name)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func thing(_ e: EntitySummary) -> some View {
        let on = picked.contains(e.id)
        return Button {
            toggle(e.id)
        } label: {
            HStack(spacing: Space.s) {
                PictureView(picture: e.picture, name: e.name, id: e.id, size: .row)
                VStack(alignment: .leading, spacing: 2) {
                    Text(e.name).hfText(.item).foregroundStyle(Palette.ink)
                    if let k = e.kindLabel { Text(k).hfText(.body).foregroundStyle(Palette.ink2) }
                }
                Spacer(minLength: 0)
                if on { Image(systemName: "checkmark").foregroundStyle(Palette.ink).fontWeight(.semibold) }
            }
            .frame(minHeight: Space.tapTarget)
            .contentShape(Rectangle())
        }
        .listRowBackground(Palette.row)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func toggle(_ id: RowID) {
        Haptics.selection()
        if picked.contains(id) { picked.remove(id) } else { picked.insert(id) }
    }
}

/// Faces and names in a row ("Who's it for?" on an event's sheet, "What it's about" on a to-do's), or `none` in
/// ink 2.
struct FacesLine: View {
    let ids: [RowID]
    let none: String
    @Environment(HomeStore.self) private var store

    var body: some View {
        let faces = ids.compactMap { store.face($0) }
        if faces.isEmpty {
            Text(none).hfText(.body).foregroundStyle(Palette.ink2)
        } else {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: Space.s) { ForEach(faces, id: \.id) { f in chip(f) } }
                VStack(alignment: .leading, spacing: Space.xs) { ForEach(faces, id: \.id) { f in chip(f) } }
            }
        }
    }

    private func chip(_ f: (picture: String?, name: String, id: String)) -> some View {
        HStack(spacing: Space.xs) {
            PictureView(picture: f.picture, name: f.name, id: f.id, size: .row)
            Text(f.name).hfText(.item).foregroundStyle(Palette.ink)
        }
        .accessibilityElement(children: .combine)
    }
}

/// Taps that wrap onto as many lines as they need (New event's days), so every one is reachable and whole at any
/// text size.
struct WrappingRow: Layout {
    var spacing: CGFloat = Space.xs

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let rows = arrange(proposal.width ?? .infinity, subviews)
        return CGSize(width: proposal.width ?? rows.map(\.width).max() ?? 0, height: rows.reduce(0) { $0 + $1.height } + spacing * CGFloat(max(0, rows.count - 1)))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = bounds.minY
        for row in arrange(bounds.width, subviews) {
            var x = bounds.minX
            for i in row.items {
                let size = subviews[i].sizeThatFits(.unspecified)
                subviews[i].place(at: CGPoint(x: x, y: y), proposal: ProposedViewSize(width: min(size.width, bounds.width), height: size.height))
                x += min(size.width, bounds.width) + spacing
            }
            y += row.height + spacing
        }
    }

    private func arrange(_ width: CGFloat, _ subviews: Subviews) -> [(items: [Int], width: CGFloat, height: CGFloat)] {
        var rows: [(items: [Int], width: CGFloat, height: CGFloat)] = []
        var current: (items: [Int], width: CGFloat, height: CGFloat) = ([], 0, 0)
        for i in subviews.indices {
            let size = subviews[i].sizeThatFits(.unspecified)
            let w = min(size.width, width)
            if !current.items.isEmpty && current.width + spacing + w > width {
                rows.append(current)
                current = ([], 0, 0)
            }
            current.width += (current.items.isEmpty ? 0 : spacing) + w
            current.height = max(current.height, size.height)
            current.items.append(i)
        }
        if !current.items.isEmpty { rows.append(current) }
        return rows
    }
}
