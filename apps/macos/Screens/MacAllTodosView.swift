import SwiftUI

// All to-dos on a Mac (docs/app.md section 12; TodosScreen.swift on the iPhone): opened from the last row of What
// needs you, in Today's place, titled "To-dos" with Today to go back (⌘[). Every open to-do in the household,
// whoever's doing it, in "Today" (due today or before), "This week", "Later" and "Anytime"; a to-do that stopped
// showing stays in its group with the reason. "Done lately" (the last two weeks) is folded at the foot; a filled
// check there takes the tick back. The rows act as on Today. `+` in the bar adds one.

struct MacAllTodosView: View {
    let store: HomeStore
    @Bindable var router: MacRouter

    @State private var holding = MacDoneHolding()
    @State private var doneOpen = false
    @State private var doneLately: [TodoSheet] = []
    /// The to-do shown beside the list (the first, to start), where the window has room for both.
    @State private var chosen: RowID?
    private var model: TodayModel { .shared }

    /// A collection place, laid out as a split, edge to edge (MacSurface.swift, ADR 006): the open to-dos grouped in
    /// the index column on the paper (340 pt, under "To-dos", the way back to Today and the one +), the chosen to-do
    /// on the white beside it; in a narrow window (under 760 pt) the list alone, under the place's header, where a
    /// click opens the to-do's sheet. With nothing open and nothing done lately, one card says so.
    var body: some View {
        let today = store.today
        let openCount = model.todos.filter { !$0.done }.count
        let overdueCount = model.todos.filter { !$0.done && ($0.due.map { $0 < today } ?? false) }.count
        let subtitle: String = {
            if openCount == 0 { return "All caught up" }
            let openWord = openCount == 1 ? "1 open" : "\(openCount) open"
            return overdueCount > 0 ? "\(openWord) \u{00B7} \(overdueCount) overdue" : openWord
        }()

        return GeometryReader { geo in
            let twoPane = geo.size.width >= 760
            if model.loaded, TodoGroups.group(model.todos, today: store.today, weekStarts: model.weekStarts).isEmpty {
                // Nothing open and nothing done lately: the place's header on the paper, and one card saying so.
                VStack(alignment: .leading, spacing: MacPage.gutter) {
                    pageHeader(subtitle)
                    MacZeroCard {
                        MacEmptyState(symbol: "checkmark", title: "All caught up", line: MacAllTodosView.caughtUpLine(canChange: !store.cannotChange),
                                      centred: true, sunny: true) {
                            if !store.cannotChange {
                                Button { router.activeSheet = .newTodo(nil) } label: { MacHeaderLabel("New to-do") }
                                    .buttonStyle(.macHeaderQuiet)
                            }
                        }
                    }
                }
                .macPage(sidebarShown: router.sidebarShown)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if twoPane {
                MacSplitView(indexWidth: Self.indexWidth) {
                    VStack(spacing: 0) {
                        MacSplitIndexHeader("To-dos", subtitle: subtitle) {
                            backToToday
                        } action: {
                            if !store.cannotChange {
                                Button { router.activeSheet = .newTodo(nil) } label: { Label("New to-do", systemImage: "plus") }
                                    .buttonStyle(.macHeaderSunSymbol)
                                    .help("New to-do")
                                    .accessibilityLabel("New to-do")
                            }
                        }
                        MacHairline()
                        list(pane: true)
                            .environment(\.macChosenRaised, true)
                    }
                } detail: {
                    if let chosen {
                        MacTodoDetailSheet(todoID: chosen, store: store, router: router,
                                           standIn: MacAllTodosView.standIn(chosen, store: store), onClose: { self.chosen = nil }, inPane: true)
                            .id(chosen)
                            // The pane's measure, in its middle: its lines and its switch never run a wide window's width.
                            .macSplitMeasure()
                    } else {
                        Text("Choose a to-do.")
                            .macText(.lead)
                            .foregroundStyle(MacPalette.ink2)
                            .frame(maxWidth: .infinity, maxHeight: .infinity)
                    }
                }
                .onAppear { if chosen == nil { chosen = TodoGroups.group(model.todos, today: store.today, weekStarts: model.weekStarts).first?.todos.first?.id } }
                .onChange(of: model.loaded) { _, _ in
                    if chosen == nil { chosen = TodoGroups.group(model.todos, today: store.today, weekStarts: model.weekStarts).first?.todos.first?.id }
                }
            } else {
                MacSplitStack {
                    pageHeader(subtitle)
                } detail: {
                    list(pane: false)
                }
            }
        }
        .background(MacPalette.paper)
        .ignoresSafeArea(.container, edges: .top)
    }

    /// The index column's width.
    static let indexWidth: CGFloat = 340

    /// The way back to Today (⌘[), beside the place's name.
    private var backToToday: some View {
        Button { router.todayAllTodos = false } label: {
            MacHeaderLabel("Today", symbol: "chevron.left")
        }
        .buttonStyle(.macHeaderQuiet)
        .keyboardShortcut("[", modifiers: .command)
        .help("Back to Today (⌘[)")
        .accessibilityLabel("Back to Today")
    }

    /// The place's header on the paper, where there's no index to hold it: with nothing to show, and in a narrow
    /// window.
    private func pageHeader(_ subtitle: String) -> some View {
        MacPageHeader("To-dos", subtitle: subtitle) {
            backToToday
        } trailing: {
            if !store.cannotChange {
                Button { router.activeSheet = .newTodo(nil) } label: {
                    MacHeaderLabel("New to-do")
                }
                .buttonStyle(.macHeaderSun)
                .help("New to-do")
                .accessibilityLabel("New to-do")
            }
        }
    }

    /// Under "All caught up": nothing waits, and for someone who can add, what a to-do is for.
    static func caughtUpLine(canChange: Bool) -> String {
        canChange ? "Nothing needs you right now. A to-do keeps what's next: a form to send back, a call to make."
            : "Nothing needs you right now."
    }

    /// The preview home reads no sheets of its own: one made from the row (the walk-through's pictures, and a to-do
    /// opened by a click in a debug build's preview home). Nil in a release build.
    static func standIn(_ id: RowID, store: HomeStore) -> TodoSheet? {
        #if DEBUG
        guard let todo = TodayModel.shared.todos.first(where: { $0.id == id }) else { return nil }
        return MacTodaySnapshots.standIn(todo, store: store)
        #else
        return nil
        #endif
    }

    private func list(pane: Bool) -> some View {
        let today = store.today
        let groups = TodoGroups.group(model.todos, today: today, weekStarts: model.weekStarts)
        return ScrollView {
            VStack(alignment: .leading, spacing: MacSpace.l) {
                if model.loaded && groups.isEmpty {
                    Text("Nothing needs you today.").macGroupLine()
                }
                ForEach(groups, id: \.group) { g in
                    let shown = holding.list(g.todos, key: g.group.rawValue, today: today)
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        MacCardHeading(g.group.rawValue, count: g.todos.count)
                        VStack(alignment: .leading, spacing: 0) {
                            ForEach(shown) { t in
                                MacTodoRow(todo: t, store: store, router: router, holding: holding, shown: g.todos, key: g.group.rawValue,
                                           open: pane ? { chosen = $0 } : nil, isChosen: pane ? chosen == t.id : nil)
                            }
                        }
                    }
                }
                VStack(alignment: .leading, spacing: 0) {
                    DisclosureGroup(isExpanded: $doneOpen) {
                        VStack(alignment: .leading, spacing: 0) {
                            MacHairline().padding(.bottom, MacSpace.xxs)
                            if doneLately.isEmpty {
                                Text("Nothing done in the last two weeks.").macGroupLine()
                            }
                            ForEach(doneLately) { s in doneRow(s) }
                        }
                        .padding(.top, MacSpace.xs)
                    } label: {
                        Text("Done lately").macText(.heading).foregroundStyle(MacPalette.ink)
                    }
                    .tint(MacPalette.ink2)
                }
            }
            .padding(.leading, MacSplit.indexLeading)
            .padding(.trailing, MacCard.padding)
            .padding(.vertical, MacCard.padding)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .scrollIndicators(.hidden)
        .animation(.smooth(duration: MacDoneHolding.close), value: model.todos.map(\.id))
        .task(id: store.revision) {
            await model.load(store)
            if doneOpen { await readDone() }
        }
        .onChange(of: doneOpen) { _, open in if open { Task { await readDone() } } }
    }

    /// A done row: struck, "Done October 3, by Jo"; its filled check takes the tick back; it opens its sheet.
    private func doneRow(_ s: TodoSheet) -> some View {
        HStack(spacing: MacSpace.xs) {
            if !store.cannotChange {
                Button { Task { await model.untick(s, store: store, router: router); await readDone() } } label: { MacCheck(done: true) }
                    .buttonStyle(.macGlyphHover)
                    .accessibilityLabel(Untick.words(s))
            }
            Button { router.openTodo(s.id) } label: {
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(s.title ?? "").macText(.item).foregroundStyle(MacPalette.ink).strikethrough(color: MacPalette.ink)
                        if let t = s.ticks.first {
                            Text(TodoWords.history(t, person: { store.entity($0)?.name })).macText(.body).foregroundStyle(MacPalette.ink2)
                        }
                    }
                    Spacer()
                    if let who = store.entity(s.who) {
                        MacAvatarView(store: store, id: who.id, name: who.name, picture: who.picture, size: 24)
                    }
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(MacPressDim())
        }
        // The whole row, its check too, takes the hover wash (MacHover).
        .macHover(.row)
        .opacity(0.6)
        .macRow()
        .contextMenu {
            if !store.cannotChange, Untick.offered(s) {
                Button(Untick.words(s)) { Task { await model.untick(s, store: store, router: router); await readDone() } }
            }
            Button("Open") { router.openTodo(s.id) }
        }
    }

    /// The done ones, read only when "Done lately" is opened: each one's ticks say when.
    private func readDone() async {
        let today = store.today
        var whole: [TodoSheet] = []
        for t in model.todos where t.done && !t.repeats {
            if let s = try? await store.read({ try await $0.todo(t.id, today: today) }) { whole.append(s) }
        }
        // Repeating ones done lately are kept as they stand (they come round again, and stay in their group).
        whole += model.sheets.values.filter { $0.timing.repeats }
        doneLately = TodoGroups.doneLately(whole, today: today)
    }
}
