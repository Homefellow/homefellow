import SwiftUI

// docs/app.md section 12, "All to-dos": pushed from the last row of What needs you, titled "To-dos". Groups:
// "Today" (due today or before), "This week", "Later", "Anytime" (no day), and "Done lately" folded at the bottom.
// `+` adds one. A to-do that stopped showing because what it's timed from ended stays here, with the reason. Every
// to-do in the household is listed, whoever is doing it.

struct TodosScreen: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @State private var holding = DoneHolding()
    @State private var doneOpen = false
    @State private var doneLately: [TodoSheet] = []
    @State private var adding = false
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.widthTier) private var tier
    private var model: TodayModel { .shared }
    /// The to-do open beside the list, if one is.
    private var open: RowID? { if case .todo(let id) = router.sheet { id } else { nil } }

    var body: some View {
        // The same search as Today's toolbar has, here too.
        PlaceSearch { _ in list }
    }

    @ViewBuilder private var list: some View {
        let today = store.today
        let groups = TodoGroups.group(model.todos, today: today, weekStarts: model.weekStarts)
        ScrollViewReader { proxy in
        // From medium up the to-do open beside the list is the list's selection (arrow keys, focus, VoiceOver's
        // "selected"), drawn as the ink wash; on a phone each row is its own button.
        List(selection: tier == .compact ? .constant(nil) : Binding(get: { open }, set: { if let id = $0 { router.present(.todo(id)) } })) {
            if model.loaded {
                let entries = groups.flatMap { $0.todos }
                let overdue = entries.filter { ($0.due ?? today) < today }.count
                let suffix = overdue > 0 ? " · \(overdue) overdue" : ""
                if entries.isEmpty {
                    PersonalCard {
                        Label("All caught up", systemImage: "checkmark.circle").hfText(.lead).foregroundStyle(Palette.ink)
                    }
                    .plainRow(separator: false)
                } else {
                    Text("\(entries.count) open\(suffix)").hfText(.body).foregroundStyle(Palette.ink2)
                        .id(Self.top)
                        .padding(.vertical, Space.xs).plainRow(separator: false)
                }
            }
            ForEach(groups, id: \.group) { g in
                Section {
                    let shown = holding.list(g.todos, key: g.group.rawValue)
                    ForEach(shown) { t in
                        TodoListRow(todo: t, holding: holding, shown: g.todos, key: g.group.rawValue,
                                    opening: tier == .compact ? .listRow : .bySelection)
                            .indexRow(selected: open == t.id, split: tier != .compact)
                    }
                } header: {
                    // Group headings in ink 2, under the screen's title.
                    Text(g.group.rawValue).hfText(.heading).foregroundStyle(Palette.ink2).textCase(nil)
                        .id(g.group.rawValue)
                }
            }
            // Done lately as a group like the others: its heading (with a chevron) opens its rows beneath.
            Section(isExpanded: $doneOpen) {
                if doneLately.isEmpty {
                    Text("Nothing done in the last two weeks.").hfText(.body).foregroundStyle(Palette.ink2).listRowBackground(Palette.row)
                }
                // A done row opens its sheet (with Not done after all); its filled circle un-ticks it.
                ForEach(doneLately) { s in
                    doneRow(s)
                        .tag(s.id)
                        .contextMenu {
                            if !store.cannotChange, Untick.offered(s) {
                                Button(Untick.words(s), systemImage: "arrow.uturn.backward") { Task { await model.untick(s, store: store, router: router) } }
                            }
                            Button("Open", systemImage: "doc.text") { router.present(.todo(s.id)) }
                        }
                        .indexRow(selected: open == s.id, split: tier != .compact)
                }
            } header: {
                Button { withAnimation(Motion.moving()) { doneOpen.toggle() } } label: {
                    HStack {
                        Text("Done lately").hfText(.heading).foregroundStyle(Palette.ink2).textCase(nil)
                        Spacer()
                        Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink2)
                            .rotationEffect(.degrees(doneOpen ? 90 : 0))
                    }
                    .frame(minHeight: Space.tapTarget)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
                // To VoiceOver it is the system's disclosure: "Done lately", expanded or collapsed.
                .accessibilityRepresentation {
                    DisclosureGroup(isExpanded: Binding(get: { doneOpen }, set: { open in withAnimation(Motion.moving()) { doneOpen = open } })) {
                        EmptyView()
                    } label: {
                        Text("Done lately")
                    }
                }
            }
        }
        .paperIndex()
        // Room under the large title before the first group, and at the foot to clear the tab bar.
        // In the iPad's shell (pushed over Today's board, inside the place's inspector container) the list's top
        // keeps only the status bar's inset, not the bar's, so its first group ran under the bar: the bar's height
        // is added there.
        .contentMargins(.top, Space.s + (tier != .compact ? TodosLayout.barInShell : 0), for: .scrollContent)
        .contentMargins(.bottom, typeSize.isAccessibilitySize ? 160 : FootFade.room, for: .scrollContent)
        // Opens at its top, the first group whole under the bar (pushed over the iPad's board it opened scrolled
        // a little, its first row sliced by the bar).
        .defaultScrollAnchor(.top, for: .initialOffset)
        .navigationTitle("To-dos")
        // Over the iPad's board, an inline title: a large one was drawn beside the back button over the list.
        .navigationBarTitleDisplayMode(tier == .compact ? .large : .inline)
        .toolbar {
            if !store.cannotChange {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { adding = true } label: { Image(systemName: "plus").accessibilityLabel("New to-do") }
                        .keyboardShortcut("n", modifiers: .command)
                }
            }
        }
        // The frame's search, the same as Today's (`PlaceSearch` above gives what the disc does).
        .modifier(SearchDisc())
        .sheet(isPresented: $adding) { NewTodoSheet(beforeEvent: nil) }
        .task(id: "\(store.revision)|\(today)") {
            await model.load(store)
            if doneOpen { await readDone() }
        }
        .onChange(of: doneOpen) { _, open in if open { Task { await readDone() } } }
        // At wide, the list and the to-do side by side: the first one is open from the start (as every list and
        // its item is at wide), in the inspector beside the list.
        .task(id: model.loaded) {
            guard tier == .wide, model.loaded, router.sheet == nil, let first = groups.first?.todos.first else { return }
            router.present(.todo(first.id))
            try? await Task.sleep(for: .milliseconds(450))
            proxy.scrollTo(Self.top, anchor: .top)
        }
        .refreshable { await store.syncNow() }
        }
    }

    /// A done row: its own button on a phone; from medium up the list's selection opens it.
    @ViewBuilder private func doneRow(_ s: TodoSheet) -> some View {
        let row = TodoRow(title: s.title ?? "", line: s.ticks.first.map { TodoWords.history($0, person: { store.entity($0)?.name }) },
                          who: store.face(s.who), done: true,
                          onCheck: store.cannotChange ? nil : { Task { await model.untick(s, store: store, router: router) } })
        if tier == .compact {
            Button { router.present(.todo(s.id)) } label: { row }
        } else {
            row
        }
    }

    /// The first group's heading, the list's top.
    private static let top = "todos-top"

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

/// The search disc in a page's toolbar, read from inside the page so it sees the search `PlaceSearch` gives it.
private struct SearchDisc: ViewModifier {
    @Environment(\.placeSearch) private var search

    func body(content: Content) -> some View {
        content.toolbar {
            if let search {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { search() } label: { Image(systemName: "magnifyingglass") }
                        .accessibilityLabel("Search")
                }
            }
        }
    }
}

enum TodosLayout {
    /// The inline bar's height, which the list's top misses in the iPad's shell.
    static let barInShell: CGFloat = 72
}
