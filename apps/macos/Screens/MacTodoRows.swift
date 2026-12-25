import SwiftUI

// The pieces Today, a day, All to-dos and the sheets share on a Mac (TodayParts.swift on the iPhone): a to-do row
// with its right-click menu, the moment a done row holds before the list closes over it, an added row's flash, and
// the faces: who it's for, who's doing it, what it's about.

// MARK: Done, held for a moment (docs/app.md, Motion, "Done")

/// A done row strikes, dims, holds where it was, then the list closes over it, even though the core's list no longer
/// has it. On Today it stays struck until the day ends or Today is left (TodayParts.swift's DoneHolding).
@MainActor
@Observable
final class MacDoneHolding {
    static let strike = 0.45
    static let hold = 0.9
    static let close = 0.55

    private(set) var held: [(todo: DueTodo, index: Int, list: String, keep: Bool, day: Day)] = []

    func isHeld(_ id: RowID) -> Bool { held.contains { $0.todo.id == id } }
    func holds(inListsStarting prefix: String) -> Bool { held.contains { $0.list.hasPrefix(prefix) } }

    /// One list as the core has it, with the rows held in it back in their places. A kept row goes once Undo has
    /// taken it out of the model's struck set, or the day after it was ticked.
    func list(_ now: [DueTodo], key: String, today: Day) -> [DueTodo] {
        let struck = TodayModel.shared.struck
        return Holding.merge(now, held: held.filter { $0.list == key && (!$0.keep || (struck.contains($0.todo.id) && $0.day >= today)) }
            .map { ($0.todo, $0.index) })
    }

    func release(_ id: RowID) { held.removeAll { $0.todo.id == id } }
    func releaseKept() { held.removeAll { $0.keep } }

    /// Holds `t` where it is in `shown`, runs the save, and lets it go after the strike and the hold.
    func done(_ t: DueTodo, in shown: [DueTodo], key: String, keep: Bool, today: Day, reduceMotion: Bool, save: @escaping @MainActor () async -> Void) {
        guard !isHeld(t.id) else { return }
        held.append((t, shown.firstIndex { $0.id == t.id } ?? 0, key, keep, today))
        Task { @MainActor in
            await save()
            try? await Task.sleep(for: .seconds(Self.strike + Self.hold))
            guard !keep else { return }
            withAnimation(reduceMotion ? MacMotion.reduced : MacMotion.settle(Self.close)) {
                held.removeAll { $0.todo.id == t.id }
            }
        }
    }
}

/// The line through a done title, drawn from its leading edge across every line of the title over the strike
/// (Motion, Done), never there whole in one frame: the title's own strikethrough in ink over clear words, revealed
/// by a mask that grows from the leading edge. With Reduce Motion it fades in instead.
struct MacStrikeLine: View {
    let title: String
    let struck: Bool
    var colour: Color = MacPalette.ink
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        Text(title)
            .macText(.item)
            .foregroundStyle(.clear)
            .strikethrough(true, color: colour)
            .fixedSize(horizontal: false, vertical: true)
            .mask(alignment: .leading) {
                GeometryReader { g in
                    Rectangle().frame(width: reduceMotion || struck ? g.size.width : 0)
                }
            }
            .opacity(reduceMotion && !struck ? 0 : 1)
            .animation(MacMotion.strike(reduceMotion: reduceMotion), value: struck)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}

// MARK: Something just added flashes (Motion, "Added")

/// The title's ground flashes sun pale and fades, 1.7 s, held for the first quarter, when `trigger` changes.
struct MacAddedFlash<T: Equatable>: ViewModifier {
    let trigger: T?
    @State private var lit = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .background(MacPalette.sunPale.opacity(lit ? 1 : 0), in: RoundedRectangle(cornerRadius: 4))
            .onChange(of: trigger) { _, now in
                guard now != nil else { return }
                lit = true
                let hold = reduceMotion ? 0.2 : 1.7 / 4
                DispatchQueue.main.asyncAfter(deadline: .now() + hold) {
                    withAnimation(reduceMotion ? .easeInOut(duration: 0.2) : .easeOut(duration: 1.7 * 3 / 4)) { lit = false }
                }
            }
    }
}

extension View {
    func macAddedFlash<T: Equatable>(_ trigger: T?) -> some View { modifier(MacAddedFlash(trigger: trigger)) }
}

// MARK: A to-do row (docs/app.md section 12)

/// A to-do row: the check marks it done (a struck row's check takes the tick back); the rest opens its sheet. A
/// right-click (the iPhone's long press and swipes): Done, Done by, Skip this time (repeating ones), Not needed
/// (a repeating one asks first), Edit. On a Mac that can't change anything: the row only.
struct MacTodoRow: View {
    let todo: DueTodo
    let store: HomeStore
    let router: MacRouter
    let holding: MacDoneHolding
    /// The list it's in and its name, for where it holds; whether a done row stays struck there (Today's lists).
    let shown: [DueTodo]
    let key: String
    var keep = false
    /// In the agenda: where the title starts, so it lines up with the events' titles (the check sits in the time's
    /// column).
    var titleEdge: CGFloat? = nil
    /// Where a click opens it, when not the inspector or its sheet (All to-dos' own column).
    var open: ((RowID) -> Void)? = nil
    /// Marked chosen by its list rather than by the inspector.
    var isChosen: Bool? = nil

    @State private var confirmStop = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    private var model: TodayModel { .shared }

    var body: some View {
        let struck = holding.isHeld(todo.id)
        let child = store.cannotChange
        HStack(spacing: MacSpace.xs) {
            if !child {
                Button { markDone(by: nil) } label: { MacCheck(done: struck) }
                    .buttonStyle(.macGlyphHover)
                    .accessibilityLabel(struck ? "Not done after all" : "Done")
                    .padding(.leading, titleEdge == nil ? 0 : 3 + MacSpace.s - 3)
                    .frame(width: titleEdge.map { $0 - MacSpace.xs }, alignment: .leading)
            } else if let titleEdge {
                Color.clear.frame(width: titleEdge - MacSpace.xs, height: 1)
            }
            Button { if let open { open(todo.id) } else { router.openTodo(todo.id) } } label: {
                HStack(spacing: MacSpace.xs) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(todo.title)
                            .macText(.item)
                            .foregroundStyle(MacPalette.ink)
                            .fixedSize(horizontal: false, vertical: true)
                            .overlay(alignment: .leading) { MacStrikeLine(title: todo.title, struck: struck) }
                            .padding(.horizontal, model.flashToken(todo.id) == nil ? 0 : MacSpace.xxs)
                            .macAddedFlash(model.flashToken(todo.id))
                        if let line = model.line(todo, today: store.today) {
                            Text(line).macText(.body).foregroundStyle(MacPalette.ink2).fixedSize(horizontal: false, vertical: true)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    if let who = store.entity(todo.who) {
                        MacAvatarView(store: store, id: who.id, name: who.name, picture: who.picture, size: 24).help(who.name)
                    }
                }
                .contentShape(Rectangle())
            }
            // The whole row (its check too) takes the hover wash, below; the words dim while pressed.
            .buttonStyle(MacPressDim())
        }
        .macSnapshotTarget("todo:\(key):\(todo.id)")
        .macPopsFrom("todo:\(key):\(todo.id)", router: router)
        .opacity(struck ? 0.5 : 1)
        // The row dims as the line strikes (Motion, Done: 0.45 s on the settle curve; with Reduce Motion, a 0.2 s
        // fade to the struck, dimmed row).
        .animation(MacMotion.strike(reduceMotion: reduceMotion), value: struck)
        .padding(.vertical, MacSpace.xxs)
        // Open in the inspector: the row stays marked chosen.
        .background(MacChosenWash(on: isChosen ?? (router.opened == .todo(todo.id))))
        // Under the pointer the whole row, check and all, takes the hover wash in the chosen wash's shape (MacHover).
        .macHover(.row(vertical: 0, radius: 6), chosen: isChosen ?? (router.opened == .todo(todo.id)))
        .macRow(MacSpace.xxs)
        .contextMenu {
            if !child {
                Button("Done") { markDone(by: nil) }
                MacDoneByMenu(store: store) { markDone(by: $0) }
                if todo.repeats { Button("Skip this time") { Task { await model.skip(todo, store: store, router: router) } } }
                Button("Not needed") { notNeeded() }
                Divider()
                Button("Edit") { router.openTodo(todo.id) }
            }
        }
        .confirmationDialog(StopWords.question(todo.title), isPresented: $confirmStop, titleVisibility: .visible) {
            Button("Stop it", role: .destructive) { Task { await model.notNeeded(todo, store: store, router: router) } }
            Button("Cancel", role: .cancel) {}
        }
    }

    private func markDone(by: RowID?) {
        // A struck row's check takes the tick back, as in Done lately.
        if holding.isHeld(todo.id) {
            withAnimation(MacMotion.strike(reduceMotion: reduceMotion)) { holding.release(todo.id) }
            model.struck.remove(todo.id)
            Task { await model.untick(todo.id, store: store, router: router) }
            return
        }
        // One moment at a time: the note ("Done · Undo") comes once the strike has drawn.
        router.holdToasts(for: MacDoneHolding.strike)
        holding.done(todo, in: shown, key: key, keep: keep, today: store.today, reduceMotion: reduceMotion) {
            if !(await model.done(todo, by: by, store: store, router: router)) { holding.release(todo.id) }
        }
    }

    private func notNeeded() {
        if todo.repeats { confirmStop = true } else { Task { await model.notNeeded(todo, store: store, router: router) } }
    }
}

/// Done on someone's behalf: everyone in the household, the person at this Mac first.
struct MacDoneByMenu: View {
    let store: HomeStore
    let action: (RowID) -> Void

    var body: some View {
        Menu("Done by") {
            ForEach(DoneLine.people(store.lists.people, me: store.me)) { p in Button(p.name) { action(p.id) } }
        }
    }
}

// MARK: Faces

/// Faces and names in a row ("Who's it for?" on an event, "What it's about" on a to-do), or `none` in ink 2.
struct MacFacesLine: View {
    let ids: [RowID]
    let none: String
    let store: HomeStore

    var body: some View {
        let faces = ids.compactMap { store.entity($0) }
        if faces.isEmpty {
            Text(none).macText(.body).foregroundStyle(MacPalette.ink2)
        } else {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: MacSpace.s) { ForEach(faces) { chip($0) } }
                VStack(alignment: .leading, spacing: MacSpace.xs) { ForEach(faces) { chip($0) } }
            }
        }
    }

    private func chip(_ e: EntitySummary) -> some View {
        HStack(spacing: MacSpace.xs) {
            MacAvatarView(store: store, id: e.id, name: e.name, picture: e.picture, size: 28,
                          symbol: MacHomeLines.symbol(e, in: store.lists))
            Text(e.name).macText(.item).foregroundStyle(MacPalette.ink)
        }
        .accessibilityElement(children: .combine)
    }
}

/// "Who's it for?" and "What's it about?": the people and animals as 44 pt portraits in a grid, then the cars,
/// things at home and those who help as rows, each with a check when chosen; Done saves it once (TodayParts.swift's
/// ForWhomPicker), in a popover.
struct MacForWhomPicker: View {
    let title: String
    let chosen: Set<RowID>
    let store: HomeStore
    let done: (Set<RowID>) -> Void
    @State private var picked: Set<RowID> = []

    var body: some View {
        // A popover that asks: its name, the household to choose from, then a modal's foot with its one verb, Done.
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: MacSpace.s) {
                Text(title).macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                ScrollView {
                    VStack(alignment: .leading, spacing: MacSpace.m) {
                        let faces = store.lists.people + store.lists.animals
                        if !faces.isEmpty {
                            LazyVGrid(columns: [GridItem(.adaptive(minimum: 76), spacing: MacSpace.s)], alignment: .leading, spacing: MacSpace.m) {
                                ForEach(faces) { face($0) }
                            }
                        }
                        let things = store.lists.vehicles + store.lists.appliances + store.lists.providers
                        if !things.isEmpty {
                            VStack(spacing: 0) { ForEach(things) { thing($0) } }
                        }
                    }
                    // Room for a chosen face's ring and tick inside the scroll.
                    .padding(.top, 2)
                }
                .frame(maxHeight: 400)
            }
            .padding(.horizontal, MacModal.margin)
            .padding(.top, MacSpace.m + 2)
            .padding(.bottom, MacSpace.s)
            MacSheetFoot(done: "Done") { done(picked) }
        }
        .frame(width: 400)
        .macPopoverPaper()
        .onAppear { picked = chosen }
    }

    private func face(_ e: EntitySummary) -> some View {
        MacFaceChoice(store: store, id: e.id, name: e.name, picture: e.picture, chosen: picked.contains(e.id)) { toggle(e.id) }
    }

    private func thing(_ e: EntitySummary) -> some View {
        let on = picked.contains(e.id)
        return Button { toggle(e.id) } label: {
            HStack(spacing: MacSpace.s) {
                MacAvatarView(store: store, id: e.id, name: e.name, picture: e.picture, size: 28, symbol: MacHomeLines.symbol(e, in: store.lists))
                VStack(alignment: .leading, spacing: 1) {
                    Text(e.name).macText(.item).foregroundStyle(MacPalette.ink)
                    if let k = e.kindLabel { Text(k).macText(.body).foregroundStyle(MacPalette.ink2) }
                }
                Spacer(minLength: 0)
                if on { Image(systemName: "checkmark").foregroundStyle(MacPalette.ink).fontWeight(.semibold) }
            }
            .macRow()
            .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover(vertical: 0))
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    private func toggle(_ id: RowID) {
        if picked.contains(id) { picked.remove(id) } else { picked.insert(id) }
    }
}

/// The household's people and animals in one row, clicked on and off (New event's "Who's it for?").
struct MacFaceToggles: View {
    @Binding var selected: Set<RowID>
    let store: HomeStore
    /// Wide enough for "Grandma Rose" under her face.
    static let tileWidth: CGFloat = 80
    /// A face's side here (`MacFaceTap`'s).
    static let faceSide: CGFloat = 40

    var body: some View {
        // The faces wrap onto another line, never sliced at the sheet's edge, in even rows (never one left alone).
        MacFlowLayout(spacing: MacSpace.s, balanced: true) {
            ForEach(store.lists.people + store.lists.animals) { e in
                let on = selected.contains(e.id)
                MacFaceTap(store: store, entity: e, on: on) {
                    if on { selected.remove(e.id) } else { selected.insert(e.id) }
                }
                // One width for every face, so the rows line up in columns whatever the names.
                .frame(width: Self.tileWidth)
            }
        }
        .padding(.vertical, MacSpace.xxs)
    }
}

/// Who's doing it: Anyone (chosen to start), then everyone who's a person, children too.
struct MacWhoToggles: View {
    @Binding var who: RowID?
    let store: HomeStore

    var body: some View {
        // The faces wrap onto another line in the form's column, never sliced at its edge or scrolled sideways.
        MacFlowLayout(spacing: MacSpace.xs) {
            // Anyone: no face of its own, so its symbol on the row's white, ringed in ink once chosen.
            MacFaceChoiceTile(name: "Anyone", chosen: who == nil, size: MacFaceToggles.faceSide, action: { who = nil }) {
                ZStack {
                    Circle().fill(MacPalette.row)
                    Circle().strokeBorder(who == nil ? MacPalette.ink : MacPalette.ink.opacity(MacFieldBox.edge), lineWidth: who == nil ? 2 : 1)
                    Image(systemName: "person.2").font(.system(size: 15, weight: .medium)).foregroundStyle(MacPalette.ink)
                }
            }
            ForEach(store.lists.people) { e in
                MacFaceTap(store: store, entity: e, on: who == e.id) { who = e.id }
            }
        }
        .padding(.vertical, MacSpace.xxs)
    }
}

/// One face to click on or off: the modal kit's face choice (`MacFaceChoice`), ringed in their own colour and ticked
/// when chosen.
struct MacFaceTap: View {
    let store: HomeStore
    let entity: EntitySummary
    let on: Bool
    let action: () -> Void

    var body: some View {
        MacFaceChoice(store: store, id: entity.id, name: entity.name, picture: entity.picture, size: MacFaceToggles.faceSide,
                      chosen: on, action: action)
    }
}

/// A row chosen with a click, checked when it is: New to-do's "When?" rows and what they open.
struct MacChoiceRow: View {
    let words: String
    var line: String?
    let on: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: MacSpace.s) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(words).macText(.item).foregroundStyle(MacPalette.ink).fixedSize(horizontal: false, vertical: true)
                    if let line { Text(line).macText(.body).foregroundStyle(MacPalette.ink2).monospacedDigit() }
                }
                Spacer(minLength: 0)
                if on { Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(MacPalette.ink) }
            }
            .padding(.vertical, MacSpace.xs)
            .frame(minHeight: 32)
            .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover(vertical: 0))
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// A heading inside a form or sheet: Onest heading in ink.
struct MacFormHeading: View {
    let words: String
    init(_ words: String) { self.words = words }
    var body: some View {
        Text(words).macText(.heading).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
    }
}
