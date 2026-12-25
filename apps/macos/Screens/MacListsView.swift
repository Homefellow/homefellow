import SwiftUI

// Lists on a Mac (docs/app.md section 23; shown only when Lists is turned on in Household apps), the iPhone's lists in
// the Mac's shape: a collection place, laid out as a split, edge to edge (MacSurface.swift, ADR 006). The index column
// on the paper has "Lists" and how much there is to get at its head with the one + (New list, for a grown-up), then
// the family's lists (Groceries first, then the others by name, each with its picture, how much is still to get and
// the faces of the others who added it, and ••• for a grown-up); the open one is a small raised card. Beside it, on
// the row's white to the window's edges, the open list: its picture, its name and how much is to get, Share and •••
// (Clear ticked off, Edit list, Keep off family screens, Delete list); the field (Return adds; the mic adds each pause
// as one thing) with, right under it, the things ticked off before as one-click "Add again" chips; then what's to get
// on a ruled sheet, newest first, each with a check and the small face of who added it when it wasn't you, the rules
// running on under a short list; and pinned at the pane's foot, on a quieter ground, what's ticked off, with Clear. A
// tick strikes the row, holds, and folds it into Ticked off; one click there puts it back. A thing's ••• (and its
// right-click menu) says who added it and when, with Edit and Remove for a grown-up, and Undo in the note. A list
// with nothing to get says so warmly, with the field ready. In a narrow window the lists are a row of capsules under
// the place's header, over the open list. The words are shared (Core/ListsRules.swift); nothing reads them for
// meaning. Lists have no order of their own to drag (the core keeps Groceries first, then by name; things newest
// first).

struct MacListsView: View {
    let store: HomeStore
    @Bindable var router: MacRouter

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var summaries: [ListSummary] = []
    @State private var currentList: FamilyList?
    /// The chosen list never loaded because it had been deleted.
    @State private var gone = false
    /// Things ticked a moment ago: struck, held, then folded away.
    @State private var striking: Set<RowID> = []
    @State private var listener = ListListener()
    @State private var selectedItems: Set<RowID> = []
    @State private var editingItem: ListItem?
    @State private var editText = ""
    @State private var editingList: FamilyList?
    /// The list Delete asks about.
    @State private var deleting: (id: RowID, name: String)?
    @State private var failure: String?
    @FocusState private var fieldFocused: Bool

    private var grownUp: Bool { ListsRules.grownUp(childsDevice: store.isChildsDevice, cannotChange: store.cannotChange) }

    var body: some View {
        GeometryReader { geo in
            let twoPane = geo.size.width >= 780
            let totalToGet = summaries.reduce(0) { $0 + $1.toGet }
            let summary = listsSummaryLine(count: summaries.count, totalToGet: totalToGet)
            if twoPane {
                // The split: the lists' index on the paper, the open list on the white beside it.
                MacSplitView(indexWidth: Self.directoryWidth) {
                    listsIndex(summary: summary)
                } detail: {
                    selectedListPane(stacked: false)
                }
            } else {
                // A narrow window: the place's header and the lists as capsules, over the open list.
                MacSplitStack {
                    VStack(alignment: .leading, spacing: MacSpace.s) {
                        MacPageHeader("Lists", subtitle: summary) {
                            if grownUp {
                                Button { router.addingList = true } label: { MacHeaderLabel("New list") }
                                    .buttonStyle(.macHeaderSun)
                                    .help("New list")
                                    .modifier(newListPopover)
                            }
                        }
                        listsStrip
                    }
                } detail: {
                    selectedListPane(stacked: true)
                }
            }
        }
        .background(MacPalette.paper)
        .ignoresSafeArea(.container, edges: .top)
        .navigationTitle("Lists")
        .modifier(MacHidesToolbarTitle(hidden: true))
        // Lists clicked again in the sidebar: back to the first list (Groceries), as the iPhone pops the open list.
        .onChange(of: router.toTop[.lists]) { _, _ in router.selectedListID = summaries.first?.id }
        .task(id: "\(store.revision)-\(router.selectedListID ?? "")") { await load() }
        .onChange(of: router.selectedListID) { _, _ in
            Task { await listener.stop() }
            selectedItems = []
            editingItem = nil
            editText = ""
            failure = nil
        }
        .modifier(SpeechLifecycle(access: store.accessGeneration, check: listener.check, close: listener.stop))
        .sheet(item: $editingList) { list in
            MacEditListSheet(store: store, list: list) {
                editingList = nil
                Task { await load() }
            }
        }
        .confirmationDialog(deleting.map { MacAskFirst.deleteList($0.name) } ?? "",
                            isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }),
                            titleVisibility: .visible, presenting: deleting) { list in
            Button("Delete \(list.name)", role: .destructive) { Task { await deleteList(list.id, name: list.name) } }
            Button("Cancel", role: .cancel) {}
        }
        .alert("Edit", isPresented: Binding(get: { editingItem != nil }, set: { if !$0 { editingItem = nil } })) {
            TextField("Name", text: $editText)
            Button("Save") { Task { await saveEdit() } }
            Button("Cancel", role: .cancel) { editingItem = nil }
        }
    }

    /// New list, in a popover hung from the button that asked for it (the index's +, or New list in a narrow
    /// window's header): a click anywhere outside it closes it, as Escape and Cancel do.
    private var newListPopover: MacNewListFrom {
        MacNewListFrom(store: store, shown: $router.addingList) { id in
            router.addingList = false
            if let id { router.selectedListID = id }
        }
    }

    // MARK: The toolbar

    /// + makes a list (the lists themselves are in the sidebar); Share sends the open list's name and what's to get;
    /// More holds the open list's actions, Delete last.
    @ToolbarContentBuilder
    private var toolbar: some ToolbarContent {
        ToolbarItemGroup(placement: .primaryAction) {
            if grownUp {
                Button { router.addingList = true } label: { Image(systemName: "plus") }
                    .help("New list")
                    .accessibilityLabel("New list")
            }
            if let list = currentList, !gone {
                ShareLink(item: MacListPage.shareText(list)) { Image(systemName: "square.and.arrow.up") }
                    .help("Share")
                    .accessibilityLabel("Share")
            }
            if grownUp, let list = currentList, list.made {
                Menu {
                    listMenu(id: list.id, name: list.name, groceries: list.groceries, made: list.made, isPrivate: list.isPrivateList,
                             tickedCount: list.ticked.count)
                } label: { Image(systemName: "ellipsis") }
                    .menuIndicator(.hidden).tint(.primary)
                    .help("More")
                    .accessibilityLabel("More")
            }
        }
    }

    /// The list's actions, as the iPhone's ••• has them, for a grown-up: on the open list's ••• and on any list's
    /// right-click menu.
    @ViewBuilder
    private func listMenu(id: RowID, name: String, groceries: Bool, made: Bool, isPrivate: Bool, tickedCount: Int?) -> some View {
        if ListsRules.mayEdit(grownUp: grownUp, made: made) {
            if let tickedCount {
                Button("Clear ticked off") { Task { await clearTicked(id) } }.disabled(tickedCount == 0)
            }
            Button("Edit list…") { Task { await openEdit(id) } }
            if ListsRules.mayKeepOffOrDelete(groceries) {
                Button(ListsRules.privacyItem(isPrivate: isPrivate)) { Task { await setPrivate(id, !isPrivate) } }
                Divider()
                Button("Delete list…", role: .destructive) { deleting = (id, name) }
            }
        }
    }

    // MARK: Self-contained Lists directory & selected list workspace

    private func listsSummaryLine(count: Int, totalToGet: Int) -> String {
        let listsWord = ListTerms.listCount(count)
        return "\(listsWord) \u{00B7} \(ListsWords.toGet(totalToGet))"
    }

    /// The split's index: "Lists" and how much there is to get, the one + (New list), then the family's lists, each
    /// with its picture, how much is to get and who added it, and its ••• for a grown-up.
    private func listsIndex(summary: String) -> some View {
        VStack(spacing: 0) {
            MacSplitIndexHeader("Lists", subtitle: summary) {
                if grownUp {
                    Button { router.addingList = true } label: { Label("New list", systemImage: "plus") }
                        .buttonStyle(.macHeaderSunSymbol)
                        .help("New list")
                        .accessibilityLabel("New list")
                        .modifier(newListPopover)
                }
            }
            MacHairline()
            ScrollView {
                VStack(alignment: .leading, spacing: 2) {
                    ForEach(summaries) { s in
                        listDirectoryRow(s)
                    }
                }
                .padding(.horizontal, MacSplit.rowInset)
                .padding(.vertical, MacSpace.xs)
            }
            .scrollIndicators(.hidden)
        }
    }

    private func listDirectoryRow(_ s: ListSummary) -> some View {
        let active = s.id == (router.selectedListID ?? currentList?.id)
        let faces = ListAdders.others(s.addedBy, me: store.me)
        return HStack(spacing: MacSpace.xxs) {
            Button { router.selectedListID = s.id } label: {
                HStack(spacing: MacSpace.s) {
                    MacListIcon(icon: s.icon ?? "list", side: 34)
                    VStack(alignment: .leading, spacing: 1) {
                        HStack(spacing: MacSpace.xxs) {
                            Text(s.name)
                                .font(active ? .macRowTitleChosen : .macRowTitle)
                                .foregroundStyle(MacPalette.ink)
                                .lineLimit(1)
                            if s.isPrivateList {
                                Image(systemName: "lock.fill")
                                    .font(.system(size: 9))
                                    .foregroundStyle(MacPalette.ink2)
                                    .accessibilityLabel("Private")
                            }
                        }
                        HStack(spacing: 6) {
                            Text(s.toGet == 0 ? "All clear" : ListsWords.toGet(s.toGet))
                                .macText(.small)
                                .foregroundStyle(MacPalette.ink2)
                                .lineLimit(1)
                            if !faces.isEmpty {
                                HStack(spacing: -5) {
                                    ForEach(faces, id: \.self) { p in
                                        if let e = store.entity(p) {
                                            MacAvatarView(store: store, id: e.id, name: e.name, picture: e.picture, size: 16)
                                                .overlay(Circle().strokeBorder(MacPalette.row, lineWidth: 1))
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Spacer(minLength: MacSpace.xxs)
                    if s.toGet > 0 {
                        MacCountChip(s.toGet, lit: active)
                            .accessibilityHidden(true)
                    }
                }
                // The picture on the head's edge (the row's card reaches into the column's margin).
                .padding(.leading, MacSplit.indexLeading - MacSplit.rowInset)
                .padding(.trailing, grownUp && s.made ? MacSpace.xxs : MacSpace.xs)
                .frame(maxWidth: .infinity, minHeight: 50, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(MacPressDim())
            .accessibilityLabel("\(s.name), \(s.toGet == 0 ? "All clear" : ListsWords.toGet(s.toGet))")
            .accessibilityAddTraits(active ? .isSelected : [])

            if grownUp, s.made {
                Menu {
                    listMenu(id: s.id, name: s.name, groceries: s.groceries, made: s.made,
                             isPrivate: s.isPrivateList, tickedCount: nil)
                } label: {
                    Image(systemName: "ellipsis")
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(MacPalette.ink2)
                        .frame(width: 26, height: 26)
                        .contentShape(Rectangle())
                }
                .menuStyle(.button)
                .buttonStyle(.macGlyphHover)
                .menuIndicator(.hidden)
                .fixedSize()
                .padding(.trailing, MacSpace.xs)
                .help("Manage \(s.name)")
                .accessibilityLabel("Manage \(s.name)")
            }
        }
        // The open list is a small raised card on the index's paper; the others take the hover's wash, row and •••
        // together.
        .background { if active { MacSplitChosen() } }
        .macHover(.tile(.rounded(MacCard.inner)), chosen: active)
        .contextMenu {
            listMenu(id: s.id, name: s.name, groceries: s.groceries, made: s.made,
                     isPrivate: s.isPrivateList, tickedCount: nil)
        }
    }

    /// Compact horizontal list strip used on narrow (< 780 pt) windows; always visible so you can switch and manage lists.
    private var listsStrip: some View {
        ScrollView(.horizontal) {
            HStack(spacing: MacSpace.xs) {
                ForEach(summaries) { s in
                    let active = s.id == (router.selectedListID ?? currentList?.id)
                    Button { router.selectedListID = s.id } label: {
                        HStack(spacing: 6) {
                            Image(systemName: ListsWords.symbol(s.icon ?? "list"))
                                .font(.system(size: 12, weight: .medium))
                                .accessibilityHidden(true)
                            Text(s.name)
                            if s.isPrivateList {
                                Image(systemName: "lock.fill").font(.system(size: 9)).accessibilityLabel("Private")
                            }
                            if s.toGet > 0 {
                                MacCountChip(s.toGet, lit: active)
                                    .padding(.trailing, -MacSpace.xxs)
                            }
                        }
                    }
                    .buttonStyle(.macHeaderQuiet(chosen: active))
                    .contextMenu {
                        listMenu(id: s.id, name: s.name, groceries: s.groceries, made: s.made,
                                 isPrivate: s.isPrivateList, tickedCount: nil)
                    }
                }
            }
        }
        .scrollIndicators(.hidden)
    }

    /// The index column's width.
    static let directoryWidth: CGFloat = 268

    @ViewBuilder
    private func selectedListPane(stacked: Bool) -> some View {
        if gone {
            Text("This list was deleted.")
                .macText(.lead)
                .foregroundStyle(MacPalette.ink2)
                .frame(maxWidth: .infinity, alignment: .leading)
                .macSplitPane(stacked: stacked, measured: true)
        } else if let list = currentList, list.id == router.selectedListID {
            listDetail(list, stacked: stacked).id(list.id)
        } else {
            Color.clear
        }
    }

    /// The open list, on the white: its head; the field to add with, and right under it the things to add again;
    /// what's to get on a ruled sheet whose rules run on to the pane's foot; and pinned there, on a quieter ground,
    /// what's ticked off.
    private func listDetail(_ list: FamilyList, stacked: Bool) -> some View {
        // Beside Ticked off, which is always in the pane: without the things it already shows.
        let chips = store.cannotChange ? [] : list.suggestions
        return VStack(spacing: 0) {
            GeometryReader { pane in
                ScrollView {
                    VStack(alignment: .leading, spacing: 0) {
                        VStack(alignment: .leading, spacing: MacSpace.m) {
                            listHead(list)
                            MacHairline()
                            if !store.cannotChange {
                                VStack(alignment: .leading, spacing: MacSpace.s) {
                                    adding(list)
                                    let draft = store.listDraft(list.id)
                                    ForEach(draft.unsent) { item in
                                        HStack {
                                            Button("Retry “\(item.text)”") {
                                                guard let pending = draft.take(retry: item) else { return }
                                                Task { await add(pending, from: draft) }
                                            }
                                            Button("Discard", role: .destructive) { draft.remove(item) }
                                        }
                                    }
                                    if !chips.isEmpty { addAgain(chips, to: list) }
                                }
                            }
                        }
                        toGet(list, chips: chips)
                        // The sheet's rules run on under the last thing, down to the pane's foot.
                        MacRuledLines()
                            .frame(maxWidth: .infinity, minHeight: MacSplit.rulePitch, maxHeight: .infinity)
                    }
                    .padding(.horizontal, MacSplit.paneMargin)
                    .padding(.top, stacked ? MacSplit.paneTopStacked : MacSplit.paneTop)
                    // The sheet keeps the pane's measure, in the pane's middle: its rules run the sheet's width,
                    // never a wide window's.
                    .frame(maxWidth: MacSplit.measure + 2 * MacSplit.paneMargin, minHeight: pane.size.height, alignment: .topLeading)
                    .frame(maxWidth: .infinity)
                }
                .scrollIndicators(.hidden)
            }
            if !list.ticked.isEmpty {
                MacHairline()
                tickedOff(list)
            }
        }
    }

    /// The open list's own head: its picture, its name, how much is to get, Share and •••.
    private func listHead(_ list: FamilyList) -> some View {
        HStack(alignment: .center, spacing: MacSpace.s) {
            MacListIcon(icon: list.icon ?? "list", side: 40)
            VStack(alignment: .leading, spacing: 1) {
                Text(list.name)
                    .macText(.title)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                    .accessibilityAddTraits(.isHeader)
                HStack(spacing: MacSpace.xs) {
                    Text(MacListPage.subtitle(toGet: list.toGet.count, ticked: list.ticked.count))
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                    if list.isPrivateList {
                        Label("Private", systemImage: "lock.fill")
                            .macText(.small)
                            .foregroundStyle(MacPalette.ink2)
                    }
                }
            }
            Spacer(minLength: MacSpace.xs)
            HStack(spacing: MacSpace.xs) {
                ShareLink(item: MacListPage.shareText(list)) {
                    Label("Share", systemImage: "square.and.arrow.up")
                }
                .buttonStyle(.macHeaderSymbol(onCard: true))
                .help("Share \(list.name)")
                .accessibilityLabel("Share")

                if grownUp, list.made {
                    Menu {
                        listMenu(id: list.id, name: list.name, groceries: list.groceries, made: list.made,
                                 isPrivate: list.isPrivateList, tickedCount: list.ticked.count)
                    } label: {
                        Label("More", systemImage: "ellipsis")
                    }
                    .menuStyle(.button)
                    .buttonStyle(.macHeaderSymbol(onCard: true))
                    .menuIndicator(.hidden)
                    .fixedSize()
                    .help("More actions for \(list.name)")
                    .accessibilityLabel("More")
                }
            }
        }
    }

    /// The things ticked off before, right under the field where the eye and the pointer already are: "Add again",
    /// then each as a one-click chip.
    private func addAgain(_ chips: [String], to list: FamilyList) -> some View {
        ScrollView(.horizontal) {
            HStack(spacing: MacSpace.xs) {
                Text("Add again")
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink2)
                    .frame(height: 30)
                    .padding(.trailing, MacSpace.xxs)
                    .accessibilityAddTraits(.isHeader)
                ForEach(chips, id: \.self) { chip in
                    MacTap(label: chip, symbol: "plus") {
                        let draft = store.listDraft(list.id)
                        Task { await add(draft.pending(chip), from: draft, tapped: true) }
                    }
                        .accessibilityLabel("Add \(chip)")
                }
            }
        }
        .scrollBounceBehavior(.basedOnSize)
    }

    /// What's to get on the ruled sheet, each a row to click with a rule under it; with nothing to get, the list says
    /// so, the field over it ready.
    private func toGet(_ list: FamilyList, chips: [String]) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            MacCardHeading("To get", count: list.toGet.count) {
                if !list.toGet.isEmpty, !store.cannotChange {
                    Text("Click one to tick it off")
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                }
            }
            .frame(height: MacSplit.rulePitch)
            .padding(.top, MacSpace.xs)
            .macRuled()

            if list.toGet.isEmpty {
                MacListAllClear(icon: list.icon ?? "list", state: MacListPage.emptyState(list, canChange: !store.cannotChange, offersAgain: !chips.isEmpty))
                    .frame(height: 2 * MacSplit.rulePitch)
                    .macRuled()
            } else {
                ForEach(list.toGet) { item in
                    // The circle stands on the heading's edge: the row's own room (and its wash under the pointer)
                    // reaches into the pane's margin, and its rule runs the sheet's width.
                    itemRow(item, struck: striking.contains(item.id))
                        .padding(.horizontal, -MacSpace.xs)
                        .macRuled()
                }
            }
            if let failure {
                Text(failure)
                    .macText(.body)
                    .foregroundStyle(MacPalette.error)
                    .padding(.top, MacSpace.xs)
            }
        }
    }

    /// What's ticked off, pinned at the pane's foot on a quieter ground: one click on a row puts it back, and Clear
    /// (for a grown-up) empties it. A long one scrolls in its own few rows, so the sheet above keeps its room.
    private func tickedOff(_ list: FamilyList) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.xxs) {
            MacCardHeading("Ticked off", count: list.ticked.count) {
                if grownUp && list.made {
                    Button("Clear") { Task { await clearTicked(list.id) } }
                        .buttonStyle(.macPanelLink)
                        .macText(.small)
                }
            }
            MacSheetScroll(fitsUpTo: 3.5 * MacSplit.rulePitch) {
                VStack(spacing: 2) {
                    ForEach(list.ticked) { item in
                        itemRow(item, struck: true)
                    }
                }
            }
            .scrollIndicators(.hidden)
            .padding(.horizontal, -MacSpace.xs)
        }
        .padding(.horizontal, MacSplit.paneMargin)
        .padding(.top, MacSpace.s)
        .padding(.bottom, MacSpace.s)
        // On the sheet's own measure; its quieter ground runs the pane's width.
        .macSplitMeasure()
        .background(MacPalette.paper.opacity(0.55))
    }

    @ViewBuilder
    private func adding(_ list: FamilyList) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            addBar(list)
            if listener.isListening {
                HStack(spacing: MacSpace.xs) {
                    Image(systemName: "waveform").foregroundStyle(MacPalette.ink)
                        .symbolEffect(.variableColor, isActive: !reduceMotion)
                    Text(listener.line).macText(.body).foregroundStyle(MacPalette.ink2)
                }
                .accessibilityElement(children: .combine)
            }
            if let speechError = listener.error {
                Text(MacListsRules.micFailure(speechError)).macText(.body).foregroundStyle(MacPalette.error)
            }
        }
    }

    private func addBar(_ list: FamilyList) -> some View {
        @Bindable var draft = store.listDraft(list.id)
        return HStack(spacing: MacSpace.s) {
            // In Lead, as a sheet's title field: the place to add, a box with room round its typing, rather than a
            // thin filter.
            MacField("Add to \(list.name)", text: $draft.text, style: .lead)
                .focused($fieldFocused)
                .onSubmit { addTyped(list) }
            if !draft.text.trimmed.isEmpty {
                // A visible way to add: nothing depends on Return.
                Button("Add") { addTyped(list) }.buttonStyle(.macPush)
            }
            if listener.offered {
                Button { toggleListening(list) } label: {
                    Image(systemName: listener.isListening ? "stop.circle.fill" : "mic.fill")
                        .font(.system(size: 16))
                        .foregroundStyle(MacPalette.ink)
                        .frame(width: MacSpace.xl, height: MacSpace.xl)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.macGlyphHover)
                .help(listener.isListening ? "Stop listening" : "Say it")
                .accessibilityLabel(listener.isListening ? "Stop listening" : "Say it")
            }
        }
    }

    /// Full-row click-to-tick item row with generous 42 pt hit target, larger readable type, and trailing ••• menu.
    private func itemRow(_ item: ListItem, struck: Bool) -> some View {
        let adder = item.added?.person.flatMap { store.entity($0) }
        let addedWords = ListsWords.addedBy(item.added, name: adder?.name, today: store.today, zone: store.zone)
        let isDone = struck || item.ticked

        return HStack(spacing: 0) {
            Button {
                guard !store.cannotChange else { return }
                Task { await tick(item) }
            } label: {
                HStack(spacing: MacSpace.s) {
                    Image(systemName: isDone ? "checkmark.circle.fill" : "circle")
                        .font(.system(size: 21))
                        .foregroundStyle(isDone ? MacPalette.ink : MacPalette.ink2)
                        .accessibilityHidden(true)
                    Text(item.text)
                        .font(.custom("Onest-Medium", size: 15))
                        .foregroundStyle(item.ticked ? MacPalette.ink2 : MacPalette.ink)
                        .strikethrough(item.ticked, color: MacPalette.ink2)
                        .overlay(alignment: .leading) { MacStrikeLine(title: item.text, struck: struck && !item.ticked, colour: MacPalette.ink2) }
                    Spacer(minLength: MacSpace.xs)
                    if let a = item.added {
                        if a.screen != nil {
                            Image(systemName: "rectangle.on.rectangle")
                                .font(.system(size: 11)).foregroundStyle(MacPalette.ink2)
                                .frame(width: 22, height: 22)
                                .background(MacPalette.paper, in: Circle())
                                .help(addedWords ?? "")
                                .accessibilityLabel("Added on a family screen")
                        } else if let adder, ListAdders.shown(adder.id, me: store.me) {
                            MacAvatarView(store: store, id: adder.id, name: adder.name, picture: adder.picture, size: 22)
                                .help(addedWords ?? "")
                                .accessibilityLabel("Added by \(adder.name)")
                        }
                    }
                }
                // The circle's own drawn edge on the heading's (its symbol carries 2 pt of room each side).
                .padding(.leading, MacSpace.xs - 2)
                .padding(.trailing, grownUp ? MacSpace.xxs : MacSpace.xs)
                .frame(maxWidth: .infinity, minHeight: 42, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(MacPressDim())
            .accessibilityLabel(item.ticked ? "Put \(item.text) back" : "Tick off \(item.text)")

            if grownUp {
                Menu {
                    itemMenu(item, addedWords: addedWords)
                } label: {
                    Image(systemName: "ellipsis")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(MacPalette.ink2)
                        .frame(width: 28, height: 28)
                        .contentShape(Rectangle())
                }
                .menuStyle(.button)
                .buttonStyle(.macGlyphHover)
                .menuIndicator(.hidden)
                .fixedSize()
                .padding(.trailing, MacSpace.xs)
                .help("Edit or remove \(item.text)")
                .accessibilityLabel("Edit or remove \(item.text)")
            }
        }
        // The whole row, its ••• too, takes one hover wash.
        .macHover(.tile(.rounded(MacCard.inner)))
        .opacity(struck && !item.ticked ? 0.5 : 1)
        .animation(MacMotion.strike(reduceMotion: reduceMotion), value: struck)
        .contextMenu { itemMenu(item, addedWords: addedWords) }
    }

    @ViewBuilder
    private func itemMenu(_ item: ListItem, addedWords: String?) -> some View {
        if let addedWords { Text(addedWords) }
        if grownUp {
            if addedWords != nil { Divider() }
            Button("Edit…") { editText = item.text; editingItem = item }
            Button("Remove", role: .destructive) { Task { await remove(item) } }
        }
    }

    // MARK: Reading

    private func load() async {
        // A failed read keeps what was last shown (the iPhone's way).
        let requested = router.selectedListID
        let fresh = try? await store.read { try await $0.familyLists() }
        guard !Task.isCancelled, router.selectedListID == requested else { return }
        summaries = MacListsRules.kept(fresh, else: summaries)
        let chosen = MacListsRules.selection(router.selectedListID, in: summaries)
        if chosen != router.selectedListID, !summaries.isEmpty {
            router.selectedListID = chosen
            return
        }
        guard let chosen else { return }
        let groceries = summaries.first { $0.id == chosen }?.groceries == true
        do {
            let l = try await store.read { try await $0.familyList(groceries ? nil : chosen) }
            guard !Task.isCancelled, router.selectedListID == chosen, chosen == l.id else { return }
            if currentList?.id != l.id { failure = nil }
            currentList = l
            gone = false
        } catch let r as CoreRefusal where r.code == .notThere || r.code == .rowNotThere || r.code == .unknownList {
            guard !Task.isCancelled, router.selectedListID == chosen else { return }
            // Deleted elsewhere: back to the first list, or say so when it never showed.
            if currentList != nil, let first = summaries.first(where: { $0.id != chosen })?.id {
                router.selectedListID = first
            } else {
                gone = true
            }
        } catch {}
    }

    // MARK: Changes

    private func addTyped(_ list: FamilyList) {
        guard !store.cannotChange else { return }
        let draft = store.listDraft(list.id)
        guard router.selectedListID == list.id, let t = draft.take() else { return }
        Task { await add(t, from: draft) }
        fieldFocused = true
    }

    private func add(_ item: ListEntryDraft.Unsent, from draft: ListEntryDraft, tapped: Bool = false) async {
        do {
            try await store.saveItem(item, from: draft, restore: !tapped)
            if router.selectedListID == item.list { failure = nil }
            await load()
        } catch is CancellationError {
            return
        } catch {
            if router.selectedListID == item.list && router.section == .lists { failure = MacWords.failure(error) }
            else { router.show(MacWords.failure(error)) }
        }
    }

    /// Ticks a thing off (it strikes, holds, then folds away), or puts a ticked one back.
    private func tick(_ item: ListItem) async {
        guard !store.cannotChange, !striking.contains(item.id) else { return }
        let ticking = !item.ticked
        let until = ContinuousClock.now.advanced(by: .milliseconds(reduceMotion ? 100 : 320))
        if ticking { striking.insert(item.id) }
        do {
            // Save on tap. Only the visual strike gets a short head start before the list refresh.
            _ = try await store.change(afterSave: {
                if ticking { try? await Task.sleep(until: until, clock: .continuous) }
            }) { try await $0.tickListItem(item.id, ticked: ticking) }
            failure = nil
            withAnimation(reduceMotion ? MacMotion.reduced : MacMotion.settle(MacDoneHolding.close)) { _ = striking.remove(item.id) }
            await load()
        } catch {
            striking.remove(item.id)
            failure = MacWords.failure(error)
        }
    }

    private func remove(_ item: ListItem) async { await remove([item]) }

    /// Removes one thing, or every selected one at once (Delete): one note, one Undo for all of them.
    private func remove(_ items: [ListItem]) async {
        guard grownUp, !items.isEmpty else { return }
        failure = await MacListsActions.remove(items, store: store, router: router)
        selectedItems.subtract(items.map(\.id))
        await load()
    }

    private func saveEdit() async {
        guard grownUp, let item = editingItem else { return }
        editingItem = nil
        let text = editText.trimmed
        guard !text.isEmpty, text != item.text else { return }
        do {
            _ = try await store.change { try await $0.editListItem(item.id, text: text) }
            failure = nil
            await load()
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func clearTicked(_ id: RowID) async {
        guard grownUp else { return }
        do {
            let d = try await store.change { try await $0.clearTicked(id) }
            failure = nil
            await load()
            router.show("Cleared ticked items", undo: { await store.undo(d.entry) })
        } catch {
            failure = MacWords.failure(error)
        }
    }

    private func setPrivate(_ id: RowID, _ isPrivate: Bool) async {
        guard grownUp else { return }
        do {
            _ = try await store.change { try await $0.setPrivate(table: "list", id, isPrivate) }
            failure = nil
            await load()
        } catch {
            failure = MacWords.failure(error)
        }
    }

    /// Edit list for any list, the open one or one right-clicked in the column.
    private func openEdit(_ id: RowID) async {
        if let currentList, currentList.id == id {
            editingList = currentList
            return
        }
        let groceries = summaries.first { $0.id == id }?.groceries == true
        do {
            editingList = try await store.read { try await $0.familyList(groceries ? nil : id) }
        } catch {
            failure = MacWords.failure(error, doing: .other)
        }
    }

    private func deleteList(_ id: RowID, name: String) async {
        guard grownUp else { return }
        do {
            let d = try await store.change { try await $0.removeList(id) }
            if router.selectedListID == id { router.selectedListID = nil }
            router.show("Deleted \(name).", undo: { await store.undo(d.entry) })
        } catch {
            failure = MacWords.failure(error)
        }
        await load()
    }

    // MARK: Saying it

    private func toggleListening(_ list: FamilyList) {
        if listener.isListening {
            Task { await listener.stop() }
            return
        }
        fieldFocused = false
        let access = store.accessGeneration
        listener.begin(names: store.everyone.map(\.name)) { said in
            guard access == store.accessGeneration, !Task.isCancelled, list.id == (router.selectedListID ?? currentList?.id) else { return }
            let draft = store.listDraft(list.id)
            await add(draft.pending(said), from: draft)
        }
    }
}

// MARK: Pieces

/// A list's page, laid out by its width: what's to get beside the chips and what was ticked off from 640 pt.
enum MacListPage {
    static let sideWidth: CGFloat = 260
    /// A plain List's own inset either side of its rows.
    static let listInset: CGFloat = 9
    /// The room round a check's circle in its 24 pt frame.
    static let checkMargin: CGFloat = 3

    static func besideColumn(width: CGFloat) -> Bool { width >= 640 }

    /// The side column's Ticked off while nothing is.
    static let nothingTicked = "Nothing ticked off yet."

    /// A list with nothing to get: all ticked off (or cleared), or new with nothing added yet.
    struct Empty: Equatable {
        /// Everything on it was got: a tick. Else the list's own picture.
        let cleared: Bool
        let title: String
        let line: String?
    }

    /// What a list with nothing to get says: "All clear" once things have been ticked off or cleared, "Nothing on
    /// this list yet" for a new one; under it how to add, for someone who can.
    static func emptyState(_ list: FamilyList, canChange: Bool, offersAgain: Bool) -> Empty {
        let cleared = !list.ticked.isEmpty || !list.chips.isEmpty
        let line: String? = !canChange ? nil
            : offersAgain ? "Type above, or add something again with one click."
            : cleared ? "Type above to add the next thing."
            : "Type above to add the first thing."
        return Empty(cleared: cleared, title: cleared ? "All clear" : "Nothing on this list yet", line: line)
    }

    /// What Share sends: the list's name, then each thing to get on a line of its own.
    static func shareText(_ list: FamilyList) -> String {
        ([list.name] + list.toGet.map { "\u{2022} \($0.text)" }).joined(separator: "\n")
    }

    /// "7 to get · 3 ticked off", or just "7 to get".
    static func subtitle(toGet: Int, ticked: Int) -> String {
        ticked == 0 ? ListsWords.toGet(toGet) : "\(ListsWords.toGet(toGet)) · \(ListsWords.tickedOff(ticked))"
    }
}

/// A list with nothing to get, in its card: a tick in the sun's pale wash once everything's been got (the list's own
/// picture for a new list), the words, and how to add.
struct MacListAllClear: View {
    let icon: String
    let state: MacListPage.Empty

    var body: some View {
        HStack(alignment: .center, spacing: MacSpace.s) {
            Image(systemName: state.cleared ? "checkmark" : ListsWords.symbol(icon))
                .font(.system(size: state.cleared ? 15 : 16, weight: .semibold))
                .foregroundStyle(state.cleared ? MacPalette.fixedInk : MacPalette.ink2)
                .frame(width: 40, height: 40)
                .background(state.cleared ? MacPalette.sun.opacity(0.55) : MacPalette.ink.opacity(0.06), in: Circle())
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                Text(state.title)
                    .macText(.lead)
                    .foregroundStyle(MacPalette.ink)
                if let line = state.line {
                    Text(line)
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink2)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .padding(.vertical, MacSpace.s)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}

/// A list in the column: its picture in an ink tile, its name (a lock when it's private), how much is to get, and up
/// to three faces of the others who added what's still to get.
struct MacListRow: View {
    let store: HomeStore
    let list: ListSummary

    var body: some View {
        HStack(spacing: MacSpace.s) {
            MacListIcon(icon: list.icon ?? "list")
            VStack(alignment: .leading, spacing: 1) {
                HStack(spacing: MacSpace.xxs) {
                    Text(list.name).macText(.item).foregroundStyle(MacPalette.ink).lineLimit(1)
                    if list.isPrivateList {
                        Image(systemName: "lock.fill").font(.system(size: 9)).foregroundStyle(MacPalette.ink2)
                            .accessibilityLabel("Private")
                    }
                }
                Text(ListsWords.toGet(list.toGet)).macText(.body).foregroundStyle(MacPalette.ink2)
            }
            Spacer(minLength: MacSpace.xs)
            HStack(spacing: -6) {
                ForEach(ListAdders.others(list.addedBy, me: store.me), id: \.self) { p in
                    if let e = store.entity(p) {
                        MacAvatarView(store: store, id: e.id, name: e.name, picture: e.picture, size: 20)
                            .overlay(Circle().strokeBorder(MacPalette.paper, lineWidth: 1.5))
                    }
                }
            }
            .accessibilityHidden(true)
        }
        .padding(.vertical, MacSpace.xxs)
        .accessibilityElement(children: .combine)
    }
}

/// A list's picture: its symbol in an ink tile (`plain`: an ink symbol on paper, for New list).
struct MacListIcon: View {
    let icon: String
    var plain = false
    var side: CGFloat = 28

    var body: some View {
        Image(systemName: plain ? icon : ListsWords.symbol(icon))
            .font(.system(size: side * 0.5, weight: .semibold))
            .foregroundStyle(plain ? MacPalette.ink : MacPalette.sheet)
            .frame(width: side, height: side)
            .background(plain ? MacPalette.row : MacPalette.ink, in: RoundedRectangle(cornerRadius: side * 0.28, style: .continuous))
            .accessibilityHidden(true)
    }
}

/// The seven pictures, seven across in the form's width, each the modal kit's picture tile (`MacIconTile`): the chosen
/// one filled ink and lifted a little, the others the row's white with an edge (New list and Edit list).
struct MacListIconGrid: View {
    @Binding var selected: String

    static let tile: CGFloat = MacIconTile.side
    static let gap: CGFloat = MacIconTile.gap
    /// The grid's width: what the form is made wide enough for.
    static var width: CGFloat { CGFloat(ListsWords.icons.count) * tile + CGFloat(ListsWords.icons.count - 1) * gap }

    var body: some View {
        HStack(spacing: Self.gap) {
            ForEach(ListsWords.icons, id: \.self) { i in
                MacIconTile(symbol: ListsWords.symbol(i), name: ListsWords.iconName(i), chosen: selected == i) { selected = i }
            }
        }
    }
}

/// "Private" with "Never shown on a family screen." under it.
struct MacPrivateSwitch: View {
    @Binding var isOn: Bool

    var body: some View {
        MacSwitchRow("Private", footnote: "Never shown on a family screen.", isOn: $isOn)
        .padding(.horizontal, MacSpace.s)
        .padding(.vertical, MacSpace.xs + 2)
        .background(MacPalette.row, in: RoundedRectangle(cornerRadius: MacFieldBox.radius, style: .continuous))
        .overlay(RoundedRectangle(cornerRadius: MacFieldBox.radius, style: .continuous).strokeBorder(MacPalette.ink.opacity(MacFieldBox.edge)))
    }
}

// MARK: New list and Edit list

/// A list's form, as New list and Edit list both ask it: its name under its label, its picture, and (never for
/// Groceries) Private. As wide as the pictures' row and the form's margins.
struct MacListForm: View {
    @Binding var name: String
    @Binding var icon: String
    @Binding var isPrivate: Bool
    /// An example while the name is empty ("Costco").
    var namePrompt: String? = nil
    var showsPrivate = true

    static let margin: CGFloat = MacSpace.l
    static var width: CGFloat { MacListIconGrid.width + 2 * margin }

    var body: some View {
        VStack(alignment: .leading, spacing: MacSpace.m) {
            VStack(alignment: .leading, spacing: 6) {
                Text("Name").macText(.small).foregroundStyle(MacPalette.ink2)
                MacField("Name", text: $name, prompt: namePrompt, style: .lead)
            }
            VStack(alignment: .leading, spacing: 6) {
                Text("Picture").macText(.small).foregroundStyle(MacPalette.ink2)
                MacListIconGrid(selected: $icon)
            }
            if showsPrivate {
                MacPrivateSwitch(isOn: $isPrivate)
            }
        }
    }
}

/// Hangs New list's popover from the button it's put on.
struct MacNewListFrom: ViewModifier {
    let store: HomeStore
    @Binding var shown: Bool
    let done: (RowID?) -> Void

    func body(content: Content) -> some View {
        content.popover(isPresented: $shown, arrowEdge: .bottom) {
            MacNewListPopover(store: store, done: done)
        }
    }
}

/// A new list, in a popover from the + that asked for it: a name, a picture and Private, then Cancel and Add list
/// (the sun). Return presses Add list; Escape, Cancel or a click outside closes it. A refusal is said in it.
struct MacNewListPopover: View {
    @State private var delivery = ListDelivery()
    let store: HomeStore
    let done: (RowID?) -> Void
    @State private var name = ""
    @State private var icon = "list"
    @State private var isPrivate = false
    @State private var failure: String?
    @State private var busy = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: MacSpace.m) {
                Text("New list").macText(.lead).foregroundStyle(MacPalette.ink).accessibilityAddTraits(.isHeader)
                MacListForm(name: $name, icon: $icon, isPrivate: $isPrivate, namePrompt: "Costco")
            }
            .padding(.horizontal, MacListForm.margin)
            .padding(.top, MacSpace.m + 2)
            .padding(.bottom, MacModal.bottom)
            // The modal kit's foot, as a sheet's: Cancel (Escape) and the sun (Return) under a hairline.
            MacSheetFoot(failure: failure, cancel: { done(nil) }) {
                (title: "Add list", enabled: !name.trimmed.isEmpty && !busy, action: { Task { await add() } })
            }
        }
        .frame(width: MacListForm.width)
        // The paper, the popover's arrow with it.
        .macPopoverPaper()
    }

    private func add() async {
        let trimmed = name.trimmed
        guard !busy, !trimmed.isEmpty else { return }
        busy = true
        defer { busy = false }
        do {
            let request = delivery.request(.create(name: trimmed, icon: icon, isPrivate: isPrivate))
            let d = try await store.saveList(request)
            done(d.id)
        } catch {
            failure = MacWords.failure(error)
        }
    }
}

/// Editing a list, in a sheet: its name, picture and (never for Groceries) Private; Save sends only what changed,
/// with no note.
struct MacEditListSheet: View {
    @State private var delivery = ListDelivery()
    let store: HomeStore
    let list: FamilyList
    let done: () -> Void
    @State private var name: String
    @State private var icon: String
    @State private var isPrivate: Bool
    @State private var failure: String?
    @State private var busy = false

    init(store: HomeStore, list: FamilyList, done: @escaping () -> Void) {
        self.store = store
        self.list = list
        self.done = done
        _name = State(initialValue: list.name)
        _icon = State(initialValue: ListsRules.startingIcon(list.icon, groceries: list.groceries))
        _isPrivate = State(initialValue: list.isPrivateList)
    }

    var body: some View {
        MacModalSheet("Edit list", width: MacListForm.width, close: done) {
            MacListForm(name: $name, icon: $icon, isPrivate: $isPrivate, showsPrivate: ListsRules.mayKeepOffOrDelete(list.groceries))
        } foot: {
            MacSheetFoot(failure: failure, cancel: done) {
                (title: "Save", enabled: !name.trimmed.isEmpty && !busy, action: { Task { await save() } })
            }
        }
    }

    private func save() async {
        let trimmed = name.trimmed
        guard !trimmed.isEmpty else { return }
        busy = true
        defer { busy = false }
        do {
            let change = ListsRules.ListEdit(name: trimmed, icon: icon, isPrivate: isPrivate, from: list)
            if let form = change.form(for: list.id) {
                _ = try await store.saveList(delivery.request(form))
            }
            done()
        } catch {
            failure = MacWords.failure(error)
        }
    }
}
