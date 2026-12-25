import AppKit
import SwiftUI
import UniformTypeIdentifiers

// Native macOS Address book (shown only when "Address book" is on in Household apps, and never on a shared
// device): the households the family sends holiday cards to, a collection place laid out as a split, edge to edge
// (MacSurface.swift, ADR 006). The index column on the paper has "Address book" and the year's cards in a line at its
// head with the one + (Add household), then the filter, the chips (On the list and Missing an address with how many,
// then the tags) and each household with its marks for the year. Beside it, on the white to the window's edges, the
// household: the card year's pill and More at its head, its address and the address check to copy,
// how to reach them, its tags, notes and cards by year, with Edit and Remove. Import CSV… (a panel, or a file
// dropped on the view) previews first; Export CSV… writes a printing service's file. A child's Mac reads and
// exports, and changes nothing.

struct MacContactsView: View {
    let store: HomeStore
    @Bindable var router: MacRouter

    /// The households shown, as the search and chips ask, each with the year's card.
    @State private var contacts: [Contact] = []
    /// Every household, with the year's card: for the tag chips and the summary.
    @State private var everyone: [Contact] = []
    @State private var detail: Contact?
    /// The household chosen was removed (on another device): its pane says so rather than jumping to another.
    @State private var detailGone = false
    @State private var loaded = false
    @State private var query = ""
    @State private var tag: String?
    @State private var missingOnly = false
    @State private var onListOnly = false
    @State private var year = ""
    /// Whether the chips run on past either edge of their row, for its fade.
    @State private var chipOverflow = MacChipOverflow()
    @State private var editing: MacContactEditing?
    @State private var removing: Contact?
    @State private var importing: MacContactsFile?
    @State private var exporting = false
    @State private var dropTargeted = false
    @State private var failure: String?

    /// A grown-up's Mac: adds, edits, removes, imports and ticks cards.
    private var canChange: Bool { !store.cannotChange && !store.isChildsDevice }
    private var shownYear: String { year.isEmpty ? String(store.today.year) : year }
    private var loadKey: String { "\(store.revision)|\(query)|\(tag ?? "")|\(missingOnly)|\(onListOnly)|\(shownYear)" }

    var body: some View {
        GeometryReader { geo in
            if loaded, everyone.isEmpty, query.isEmpty {
                // No households at all yet: the place's header on the paper, and one card saying what the address
                // book is for and the two ways to fill it.
                VStack(alignment: .leading, spacing: MacSpace.s) {
                    contactsHeader
                    MacZeroCard {
                        MacEmptyState(symbol: "envelope", title: ContactsWords.emptyList(anyAtAll: false),
                                      line: MacContactsPane.zeroLine(canChange: canChange), centred: true) {
                            if canChange {
                                Button { editing = MacContactEditing(contact: nil) } label: { MacHeaderLabel("Add household") }
                                    .buttonStyle(.macHeaderQuiet)
                                Button { chooseFile() } label: { MacHeaderLabel("Import CSV…", symbol: "square.and.arrow.down") }
                                    .buttonStyle(.macHeaderQuiet)
                            }
                        }
                    }
                }
                .macPage(sidebarShown: router.sidebarShown)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                // The split: the households' index on the paper (narrower in a narrow window, so the household keeps
                // its room), the open household on the white beside it.
                MacSplitView(indexWidth: MacColumnsWidth.list(preferred: Self.indexWidth, available: geo.size.width)) {
                    contactsIndex
                } detail: {
                    detailPane
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(MacPalette.paper)
        .ignoresSafeArea(.container, edges: .top)
        .navigationTitle(ContactsWords.title)
        .modifier(MacHidesToolbarTitle(hidden: true))
        .task(id: loadKey) { await load() }
        .task(id: "\(router.selectedContactID ?? "")-\(store.revision)") { await loadDetail() }
        .dropDestination(for: URL.self) { urls, _ in
            guard canChange, let url = urls.first(where: Self.isTable) else { return false }
            openFile(url)
            return true
        } isTargeted: { targeted in
            dropTargeted = targeted && canChange
        }
        .overlay {
            if dropTargeted {
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .strokeBorder(MacPalette.ink, style: StrokeStyle(lineWidth: 2, dash: [8, 6]))
                    .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(MacPalette.paper.opacity(0.9)))
                    .overlay {
                        Label("Drop to import", systemImage: "tray.and.arrow.down")
                            .macText(.lead)
                            .foregroundStyle(MacPalette.ink)
                    }
                    .padding(MacSpace.m)
                    .allowsHitTesting(false)
            }
        }
        .sheet(item: $editing) { e in
            MacContactEditorSheet(store: store, editing: e.contact, knownTags: ContactsWords.allTags(everyone)) { id in
                router.selectedContactID = id
                router.showToast(e.contact == nil ? "Added" : "Saved")
            }
        }
        .sheet(item: $importing) { file in
            MacContactsImportSheet(store: store, file: file, year: shownYear) { result in
                router.showToast(ContactsWords.imported(result))
            }
        }
        .sheet(isPresented: $exporting) {
            MacContactsExportSheet(store: store, tags: ContactsWords.allTags(everyone), years: ContactsWords.years(around: store.today)) { file in
                router.showToast("Saved \(ContactsWords.households(file.rows))")
            }
        }
        .confirmationDialog(removing.map { "Remove \($0.label)?" } ?? "", isPresented: Binding(
            get: { removing != nil },
            set: { if !$0 { removing = nil } }
        ), titleVisibility: .visible, presenting: removing) { c in
            Button("Remove", role: .destructive) { Task { await remove(c) } }
            Button("Cancel", role: .cancel) {}
        }
    }

    // MARK: The toolbar

    /// + adds a household (or imports a CSV); Edit for the open household; More holds Export CSV, the address check
    /// and Remove, last.
    @ToolbarContentBuilder
    private var toolbar: some ToolbarContent {
        ToolbarItemGroup(placement: .primaryAction) {
            if canChange {
                Menu {
                    Button("Add a Household…") { editing = MacContactEditing(contact: nil) }
                    Button("Import CSV…") { chooseFile() }
                } label: { Image(systemName: "plus") } primaryAction: {
                    editing = MacContactEditing(contact: nil)
                }
                .menuIndicator(.hidden).tint(.primary)
                .help("Add a household")
                .accessibilityLabel("Add a household")
            }
            if let detail, canChange {
                Button { editing = MacContactEditing(contact: detail) } label: { Image(systemName: "pencil") }
                    .help("Edit…")
                    .accessibilityLabel("Edit")
            }
            Menu {
                if let detail {
                    Button("Copy Address Check") { copy(ContactsWords.addressCheck(detail), note: "Copied the address check") }
                    Divider()
                }
                if canChange { Button("Import CSV…") { chooseFile() } }
                Button("Export CSV…") { exporting = true }
                if let detail, canChange {
                    Divider()
                    Button("Remove…", role: .destructive) { removing = detail }
                }
            } label: { Image(systemName: "ellipsis") }
                .menuIndicator(.hidden).tint(.primary)
                .help("More")
                .accessibilityLabel("More")
        }
    }

    /// The place's header on the paper, while there are no households (the index holds it once there are): its
    /// name, More (Import and Export), and Add household.
    private var contactsHeader: some View {
        MacPageHeader(ContactsWords.title, subtitle: ContactsWords.summary(everyone),
                      subtitleParts: MacContactsPane.summaryLines(ContactsWords.summary(everyone))) {
            moreMenu

            if canChange {
                Button { editing = MacContactEditing(contact: nil) } label: { MacHeaderLabel("Add household") }
                    .buttonStyle(.macHeaderSun)
            }
        }
    }

    /// The index column's width (narrower when the window is).
    static let indexWidth: CGFloat = 300

    /// The split's index: "Address book" and the year's cards in a line, the one + (Add household), the filter and
    /// the chips that choose which households show, then the households.
    private var contactsIndex: some View {
        VStack(spacing: 0) {
            MacSplitIndexHeader(ContactsWords.title, subtitle: MacContactsPane.cardsLine(everyone)) {
                if canChange {
                    Button { editing = MacContactEditing(contact: nil) } label: { Label("Add household", systemImage: "plus") }
                        .buttonStyle(.macHeaderSunSymbol)
                        .help("Add household")
                        .accessibilityLabel("Add household")
                }
            }
            MacFilterField(text: $query, prompt: "Filter households", width: nil)
                .padding(.horizontal, MacSplit.rowInset)
            contactsChips
                .padding(.top, MacSpace.xs)
                .padding(.bottom, MacSpace.s - 2)
            MacHairline()
            listRows
        }
    }

    /// The year whose cards the list shows, and More: at the open pane's head, with or without a household open.
    private var paneControls: some View {
        HStack(spacing: MacSpace.xs) {
            MacSegmented(options: ContactsWords.years(around: store.today).map { (value: $0, label: $0) },
                         selection: Binding(get: { shownYear }, set: { year = $0 }), onCard: true, name: "Card year")
            moreMenu
        }
    }

    private var moreMenu: some View {
            Menu {
                if let detail {
                    Button("Copy Address Check") { copy(ContactsWords.addressCheck(detail), note: "Copied the address check") }
                    if canChange {
                        Button("Edit \(detail.label)…") { editing = MacContactEditing(contact: detail) }
                    }
                    Divider()
                }
                if canChange { Button("Import CSV…") { chooseFile() } }
                Button("Export CSV…") { exporting = true }
                if let detail, canChange {
                    Divider()
                    Button("Remove \(detail.label)…", role: .destructive) { removing = detail }
                }
            } label: {
                Label("More", systemImage: "ellipsis")
            }
            .menuStyle(.button)
            .buttonStyle(.macHeaderSymbol(onCard: !everyone.isEmpty))
            .menuIndicator(.hidden)
            .fixedSize()
            .help("More actions")
            .accessibilityLabel("More")
    }

    /// Which households show: the two card filters with how many each holds, then the family's own tags; they scroll
    /// sideways in the index, fading at its trailing edge rather than being cut mid-word.
    private var contactsChips: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 6) {
                MacContactChip(title: "On the list", count: everyone.filter(\.onCardList).count, on: onListOnly) { onListOnly.toggle() }
                MacContactChip(title: "Missing an address", count: everyone.filter { $0.onCardList && $0.isMissingAddress }.count, on: missingOnly) { missingOnly.toggle() }
                ForEach(ContactsWords.allTags(everyone), id: \.self) { t in
                    MacContactChip(title: ContactsWords.tag(t), on: tag == t) { tag = tag == t ? nil : t }
                }
            }
            .padding(.vertical, 1)
            .padding(.horizontal, MacSplit.rowInset)
        }
        .scrollIndicators(.hidden)
        .mask {
            HStack(spacing: 0) {
                Color.black
                LinearGradient(colors: [.black, .black.opacity(0)], startPoint: .leading, endPoint: .trailing)
                    .frame(width: MacSpace.l)
            }
        }
    }

    /// The households, in the index.
    private var listRows: some View {
        VStack(spacing: 0) {
            if loaded && contacts.isEmpty {
                emptyList
            } else {
                ScrollViewReader { proxy in
                    ScrollView {
                        VStack(spacing: 2) {
                            ForEach(contacts) { c in
                                let active = router.selectedContactID == c.id
                                Button { router.selectedContactID = c.id } label: {
                                    cleanContactRow(c, active: active)
                                }
                                .buttonStyle(.macTileHover(.rounded(MacCard.inner), active: !active))
                                .accessibilityAddTraits(active ? .isSelected : [])
                                .id(c.id)
                                .contextMenu {
                                    Button("Copy address check") { copy(ContactsWords.addressCheck(c), note: "Copied the address check") }
                                    if canChange {
                                        Button("Edit…") { editing = MacContactEditing(contact: c) }
                                        Button("Remove…", role: .destructive) { removing = c }
                                    }
                                }
                            }
                        }
                        .padding(.horizontal, MacSplit.rowInset)
                        .padding(.vertical, MacSpace.xs)
                    }
                    .scrollIndicators(.hidden)
                    .onChange(of: router.toTop[.contacts]) { _, _ in
                        detailGone = false
                        router.selectedContactID = contacts.first?.id
                        if let first = contacts.first?.id { withAnimation { proxy.scrollTo(first, anchor: .top) } }
                    }
                }
            }

            if let failure {
                Text(failure)
                    .macText(.body)
                    .foregroundStyle(MacPalette.error)
                    .padding(MacSpace.s)
            }
        }
        .frame(maxHeight: .infinity)
    }

    private func cleanContactRow(_ c: Contact, active: Bool) -> some View {
        HStack(spacing: MacSpace.s) {
            VStack(alignment: .leading, spacing: 1) {
                Text(c.label)
                    .font(active ? .macRowTitleChosen : .macRowTitle)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                if let missing = ContactsWords.missing(c.missingAddress) {
                    Text(missing)
                        .macText(.small)
                        .foregroundStyle(MacPalette.error)
                        .lineLimit(1)
                } else if let place = ContactsWords.place(c) {
                    Text(place)
                        .macText(.small)
                        .foregroundStyle(MacPalette.ink2)
                        .lineLimit(1)
                }
            }
            Spacer(minLength: MacSpace.xxs)
            // The year's card at a glance: on the list, sent, received (each says which in its help).
            HStack(spacing: MacSpace.xxs) {
                if c.onCardList {
                    statusDot(symbol: "list.bullet", color: MacPalette.ink2, help: "On the \(shownYear) list")
                }
                if c.cardYear?.sentOn != nil {
                    statusDot(symbol: "paperplane.fill", color: MacPalette.person("blue"), help: "Sent")
                }
                if c.cardYear?.receivedOn != nil {
                    statusDot(symbol: "envelope.open.fill", color: MacPalette.person("green"), help: "Received")
                }
            }
        }
        // The name on the head's edge; the open household a small raised card on the index's paper.
        .padding(.leading, MacSplit.indexLeading - MacSplit.rowInset)
        .padding(.trailing, MacSpace.xs)
        .frame(maxWidth: .infinity, minHeight: 52, alignment: .leading)
        .background { if active { MacSplitChosen() } }
        .contentShape(RoundedRectangle(cornerRadius: MacCard.inner, style: .continuous))
    }

    private func statusDot(symbol: String, color: Color, help: String) -> some View {
        Image(systemName: symbol)
            .font(.system(size: 10, weight: .semibold))
            .foregroundStyle(color)
            .frame(width: 22, height: 22)
            .background(color.opacity(0.12), in: Circle())
            .help(help)
            .accessibilityLabel(help)
    }

    // MARK: The list

    private var listPane: some View {
        VStack(spacing: 0) {
            searchField
                .padding(.horizontal, MacSpace.s)
                .padding(.top, MacSpace.s)

            chips
                .padding(.top, MacSpace.s)

            cardYearBar
                .padding(.horizontal, MacSpace.s)
                .padding(.vertical, MacSpace.s)

            MacHairline()

            if loaded && contacts.isEmpty {
                emptyList
            } else {
                ScrollViewReader { proxy in
                // The chosen household on the app's ink wash, as Ask's chats and the sidebar's place, never the
                // system's grey slab; ↑ and ↓ move it.
                List {
                    ForEach(contacts) { c in
                        // A click on the row chooses it (its card ticks keep their own clicks).
                        row(c)
                            .modifier(MacChosenRow(on: router.selectedContactID == c.id) { router.selectedContactID = c.id })
                            .id(c.id)
                            .contextMenu {
                                Button("Copy address check") { copy(ContactsWords.addressCheck(c), note: "Copied the address check") }
                                if canChange {
                                    Button("Edit…") { editing = MacContactEditing(contact: c) }
                                    Button("Remove…", role: .destructive) { removing = c }
                                }
                            }
                    }
                }
                .listStyle(.sidebar)
                .scrollContentBackground(.hidden)
                .focusable()
                .focusEffectDisabled()
                .onMoveCommand { direction in
                    guard let i = contacts.firstIndex(where: { $0.id == router.selectedContactID }) ?? (contacts.isEmpty ? nil : -1) else { return }
                    let next = direction == .down ? i + 1 : direction == .up ? i - 1 : i
                    if contacts.indices.contains(next) {
                        router.selectedContactID = contacts[next].id
                        proxy.scrollTo(contacts[next].id)
                    }
                }
                // The address book clicked again in the sidebar: back to its first household, at the top.
                .onChange(of: router.toTop[.contacts]) { _, _ in
                    detailGone = false
                    router.selectedContactID = contacts.first?.id
                    if let first = contacts.first?.id { withAnimation { proxy.scrollTo(first, anchor: .top) } }
                }
                }
            }

            if let failure {
                Text(failure)
                    .macText(.body)
                    .foregroundStyle(MacPalette.error)
                    .padding(MacSpace.s)
            }
        }
        .background(MacPalette.paper)
    }

    /// The Mac's own search field (its magnifier, clear button and focus ring).
    private var searchField: some View {
        MacSearchField(text: $query, prompt: "Search the address book")
    }

    /// The filter chips in one row under the search, scrolling sideways with a fade at the column's edge, so the
    /// list starts right under them (never four ragged rows of capsules).
    private var chips: some View {
        ScrollView(.horizontal) {
            HStack(spacing: MacSpace.xs) {
                MacContactChip(title: "Missing an address", on: missingOnly) { missingOnly.toggle() }
                MacContactChip(title: "On the list", on: onListOnly) { onListOnly.toggle() }
                ForEach(ContactsWords.allTags(everyone), id: \.self) { t in
                    MacContactChip(title: ContactsWords.tag(t), on: tag == t) { tag = tag == t ? nil : t }
                }
            }
            .padding(.horizontal, MacSpace.s)
        }
        .scrollIndicators(.never)
        // Faded only at an edge with more beyond (docs/app.md, Address book): chips that all fit show whole at full
        // strength; the leading fade comes once the row has scrolled.
        .onScrollGeometryChange(for: MacChipOverflow.self) { MacChipOverflow.of($0) } action: { _, now in chipOverflow = now }
        .mask(
            HStack(spacing: 0) {
                LinearGradient(colors: [chipOverflow.before ? .clear : .black, .black], startPoint: .leading, endPoint: .trailing)
                    .frame(width: MacSpace.s)
                Color.black
                // Wide enough that a chip running past the edge plainly fades away (more to scroll to), never looks cut.
                LinearGradient(colors: [.black, chipOverflow.after ? .clear : .black], startPoint: .leading, endPoint: .trailing)
                    .frame(width: MacSpace.xxxl)
            }
        )
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var cardYearBar: some View {
        VStack(alignment: .leading, spacing: MacSpace.xs) {
            // "Holiday cards" beside the years where both fit on one line; in a narrow column above them, never
            // wrapped onto two lines beside the picker.
            ViewThatFits(in: .horizontal) {
                HStack {
                    cardYearLabel.fixedSize()
                    Spacer(minLength: MacSpace.xs)
                    cardYearPicker
                }
                VStack(alignment: .leading, spacing: MacSpace.xxs) {
                    cardYearLabel
                    cardYearPicker
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            // The year's line on two lines chosen on purpose (the list, then the cards), never one word left alone.
            VStack(alignment: .leading, spacing: 2) {
                ForEach(MacContactsPane.summaryLines(ContactsWords.summary(everyone)), id: \.self) { line in
                    Text(line).macText(.body).foregroundStyle(MacPalette.ink2).lineLimit(1)
                }
            }
        }
    }

    private var cardYearLabel: some View {
        Text("Holiday cards").macText(.small).foregroundStyle(MacPalette.ink2)
    }

    private var cardYearPicker: some View {
        Picker("Year", selection: Binding(get: { shownYear }, set: { year = $0 })) {
            ForEach(ContactsWords.years(around: store.today), id: \.self) { y in
                Text(y).tag(y)
            }
        }
        .pickerStyle(.segmented)
        .labelsHidden()
        .fixedSize()
    }

    private func row(_ c: Contact) -> some View {
        VStack(alignment: .leading, spacing: MacSpace.xxs) {
            Text(c.label)
                .macText(.item)
                .foregroundStyle(MacPalette.ink)
                .lineLimit(1)
            if let missing = ContactsWords.missing(c.missingAddress) {
                Text(missing)
                    .macText(.body)
                    .foregroundStyle(MacPalette.ink2)
            } else if let place = ContactsWords.place(c) {
                Text(place)
                    .macText(.body)
                    .foregroundStyle(MacPalette.ink2)
                    .lineLimit(1)
            }
            // The year's three ticks, to tick down the list as the cards go out (docs/app.md section 25): the Mac's
            // outline checkbox, an empty square until it's on.
            if canChange {
                // Their words where all three fit whole; in a narrow column a symbol each (its words the tooltip),
                // never "On th…" and "Receiv…".
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: MacSpace.m) {
                        cardToggle("On the list", c, .onList, isOn: c.onCardList)
                        cardToggle("Sent", c, .sent, isOn: c.cardYear?.sentOn != nil)
                        cardToggle("Received", c, .received, isOn: c.cardYear?.receivedOn != nil)
                    }
                    .fixedSize()
                    HStack(spacing: MacSpace.m) {
                        cardToggle("On the list", c, .onList, isOn: c.onCardList, symbol: "list.bullet")
                        cardToggle("Sent", c, .sent, isOn: c.cardYear?.sentOn != nil, symbol: "paperplane")
                        cardToggle("Received", c, .received, isOn: c.cardYear?.receivedOn != nil, symbol: "envelope.open")
                    }
                    .fixedSize()
                }
                .padding(.top, 2)
            } else if let card = c.cardYear {
                Text(ContactsWords.cardLine(card))
                    .macText(.small)
                    .foregroundStyle(MacPalette.ink2)
            }
        }
        .padding(.vertical, MacSpace.xxs)
    }

    private func cardToggle(_ title: String, _ c: Contact, _ what: CardToggle, isOn: Bool, symbol: String? = nil) -> some View {
        Toggle(isOn: Binding(get: { isOn }, set: { on in Task { await setCard(c, what, on: on) } })) {
            if let symbol { Image(systemName: symbol).accessibilityLabel(title) } else { Text(title) }
        }
        .toggleStyle(.checkbox)
        .macText(.small)
        .foregroundStyle(MacPalette.ink2)
        .help(title)
    }

    private var emptyList: some View {
        VStack(spacing: MacSpace.m) {
            Text(ContactsWords.emptyList(anyAtAll: !everyone.isEmpty))
                .macText(.lead)
                .foregroundStyle(MacPalette.ink2)
            if everyone.isEmpty && canChange {
                // Import CSV is in the toolbar's + and More menus.
                Button("Add a household") { editing = MacContactEditing(contact: nil) }
                    .buttonStyle(.macPush)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .padding(MacSpace.l)
    }

    // MARK: The household

    /// The open household, on the white: the year's pill and More at its head's trailing end, whoever's open.
    private var detailPane: some View {
        VStack(spacing: 0) {
            ScrollView {
                if let detail {
                    MacContactDetail(contact: detail, store: store, router: router, canChange: canChange,
                                     year: String(store.today.year), copy: { text, note in copy(text, note: note) }) { paneControls }
                        .macSplitPane(measured: true)
                } else {
                    // Nobody open (none match, or the one open was removed): the year and More stay in reach.
                    VStack(spacing: 0) {
                        HStack {
                            Spacer(minLength: 0)
                            paneControls
                        }
                        .frame(minHeight: MacSplit.paneHead)
                        Text(detailGone ? MacContactsPane.removed : contacts.isEmpty ? ContactsWords.emptyList(anyAtAll: true) : "Choose a household.")
                            .macText(.lead)
                            .foregroundStyle(MacPalette.ink2)
                            .frame(maxWidth: .infinity, minHeight: 260)
                    }
                    .macSplitPane(measured: true)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    // MARK: Reading

    private func load() async {
        // Typing in the search waits a moment, so each letter doesn't read the list again.
        if !query.isEmpty, loaded {
            try? await Task.sleep(for: .milliseconds(250))
            guard !Task.isCancelled else { return }
        }
        let y = shownYear
        var filter = ContactsFilter(query: query, tag: tag, missingAddressOnly: missingOnly)
        if onListOnly { filter.year = y } else { filter.includeCardYear = y }
        let asked = filter
        do {
            let shown = try await store.read { try await $0.contacts(asked) }
            let all = try await store.read { try await $0.contacts(ContactsFilter(includeCardYear: y)) }
            guard !Task.isCancelled else { return }
            contacts = shown
            everyone = all
            failure = nil
            if let t = tag, !ContactsWords.allTags(all).contains(t) { tag = nil }
            if let id = router.selectedContactID, !shown.contains(where: { $0.id == id }), !all.contains(where: { $0.id == id }),
               detailGone || detail?.id == id {
                // Removed on another device while it was open: its pane says so (as the iPhone's page does).
            } else if router.selectedContactID == nil || !shown.contains(where: { $0.id == router.selectedContactID }) {
                router.selectedContactID = shown.first?.id
            }
        } catch {
            guard !Task.isCancelled else { return }
            failure = (error as? CoreRefusal)?.words(for: .other)
        }
        loaded = true
    }

    private func loadDetail() async {
        guard let id = router.selectedContactID else {
            detail = nil
            detailGone = false
            return
        }
        do {
            let found = try await store.read { try await $0.contact(id) }
            guard !Task.isCancelled else { return }
            detail = found
            detailGone = false
        } catch let r as CoreRefusal where r.code == .notThere {
            guard !Task.isCancelled else { return }
            detail = nil
            detailGone = true
        } catch {}
    }

    // MARK: Changing

    private func setCard(_ c: Contact, _ what: CardToggle, on: Bool) async {
        let change = CardYearChange.toggle(what, on: on, card: c.cardYear, today: store.today)
        let id = c.id, y = shownYear
        do {
            _ = try await store.change { try await $0.setCardYear(id, year: y, change) }
        } catch {
            router.showToast(ContactsWords.saveFailed(error))
        }
    }

    private func remove(_ c: Contact) async {
        let id = c.id
        do {
            let done = try await store.change { try await $0.removeContact(id) }
            if router.selectedContactID == id { router.selectedContactID = nil }
            router.showToast("Removed \(c.label)", undo: done.entry)
        } catch {
            router.showToast(ContactsWords.saveFailed(error))
        }
        removing = nil
    }

    private func copy(_ text: String, note: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
        router.showToast(note)
    }

    // MARK: Files

    private static func isTable(_ url: URL) -> Bool {
        ["csv", "tsv", "tab", "txt"].contains(url.pathExtension.lowercased())
    }

    private func chooseFile() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.commaSeparatedText, .tabSeparatedText, .plainText]
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.begin { response in
            guard response == .OK, let url = panel.url else { return }
            openFile(url)
        }
    }

    /// Reads the file off the main thread (a family's whole list can be large, and a file in iCloud Drive can wait to
    /// come down), then opens its preview.
    private func openFile(_ url: URL) {
        Task { @MainActor in
            do {
                let text = try await Task.detached(priority: .userInitiated) { try ContactsFile.read(url) }.value
                importing = MacContactsFile(csv: text, name: url.lastPathComponent)
            } catch {
                router.showToast(ShareWords.unreadable)
            }
        }
    }
}

/// The add or edit sheet's household: nil adds one.
struct MacContactEditing: Identifiable {
    let id = UUID()
    let contact: Contact?
}

/// A CSV file chosen or dropped, to preview.
struct MacContactsFile: Identifiable {
    let id = UUID()
    let csv: String
    let name: String
}

/// A filter chip: a capsule that's filled while on.
struct MacContactChip: View {
    let title: String
    /// How many it holds, said small after its words (the two card filters).
    var count: Int? = nil
    let on: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 5) {
                Text(title)
                if let count {
                    Text("\(count)").font(.custom("Onest-SemiBold", size: 11)).monospacedDigit().opacity(0.6)
                }
            }
        }
        .buttonStyle(.macCapsule(chosen: on))
        .accessibilityLabel(count.map { "\(title), \($0)" } ?? title)
    }
}

/// A label with its symbol close beside its words.
struct MacTightLabel: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        HStack(spacing: 3) {
            configuration.icon
            configuration.title
        }
    }
}

/// The address book's household pane, in words.
enum MacContactsPane {
    /// The year's line in two parts: who's on the list and missing an address, then the cards sent and received.
    static func summaryLines(_ summary: String) -> [String] {
        let parts = summary.components(separatedBy: " \u{00B7} ")
        guard parts.count > 2 else { return [summary] }
        return [parts.prefix(2).joined(separator: " \u{00B7} "), parts.dropFirst(2).joined(separator: " \u{00B7} ")]
    }

    /// The household chosen was removed on another device while it was open (the iPhone's page says the same).
    static let removed = "This household was removed."

    /// The index's one line under "Address book": the year's cards ("3 sent · 3 received"), short enough for the
    /// column. How many are on the list and missing an address is on the two filters under it.
    static func cardsLine(_ all: [Contact]) -> String {
        let onList = all.filter(\.onCardList)
        let sent = onList.filter { $0.cardYear?.sentOn != nil }.count
        let received = all.filter { $0.cardYear?.receivedOn != nil }.count
        guard !onList.isEmpty || received > 0 else { return "Nobody on the list yet" }
        return "\(sent) sent \u{00B7} \(received) received"
    }

    /// Under "No households yet": who belongs in the address book, by example, and for a grown-up the two ways in.
    static func zeroLine(canChange: Bool) -> String {
        let who = "The households you send cards to, with their addresses: grandparents, old friends, the neighbors."
        return canChange ? "\(who) Add them one at a time, or bring a whole list in from a spreadsheet." : who
    }
}

/// A household's page on the right: its address and the address check, how to reach them, the rest, and its cards.
private struct MacContactDetail<Trailing: View>: View {
    let contact: Contact
    let store: HomeStore
    @Bindable var router: MacRouter
    /// A grown-up's Mac: this year's card is switched on the page itself.
    let canChange: Bool
    /// This year, for the page's own card switches.
    let year: String
    let copy: (String, String) -> Void
    /// At the head's trailing end: the year whose cards the list shows, and More.
    @ViewBuilder var trailing: Trailing

    var body: some View {
        let thisYearsCard = contact.cardYears.first { $0.year == year }
        VStack(alignment: .leading, spacing: MacSpace.l) {
            // The household's name, where it is, and this year's card at a glance. The head runs the pane's width
            // (the year and More at its trailing end, under the name where the pane is narrow).
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                let name = VStack(alignment: .leading, spacing: 1) {
                    Text(contact.label)
                        .macText(.title)
                        .foregroundStyle(MacPalette.ink)
                        .lineLimit(1)
                        .textSelection(.enabled)
                        .accessibilityAddTraits(.isHeader)
                    if let place = ContactsWords.place(contact) {
                        Text(place).macText(.body).foregroundStyle(MacPalette.ink2).lineLimit(1)
                    }
                }
                ViewThatFits(in: .horizontal) {
                    HStack(alignment: .center, spacing: MacSpace.s) {
                        name.fixedSize()
                        Spacer(minLength: MacSpace.xs)
                        trailing
                    }
                    VStack(alignment: .leading, spacing: MacSpace.xs) {
                        HStack {
                            Spacer(minLength: 0)
                            trailing
                        }
                        name
                    }
                }
                .frame(minHeight: MacSplit.paneHead)
                let pills = MacContactCardPills.of(thisYearsCard, missing: ContactsWords.missing(contact.missingAddress))
                if !pills.isEmpty {
                    HStack(spacing: 6) {
                        ForEach(pills, id: \.words) { pill in
                            MacStatusPill(words: pill.words, symbol: pill.symbol, colour: pill.colour)
                        }
                    }
                }
            }

            // The household's groups keep a reading width under the head.
            VStack(alignment: .leading, spacing: MacSpace.l) {
            card("Address") {
                let lines = ContactsWords.addressLines(contact)
                if lines.isEmpty {
                    Text("No address yet")
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink2)
                } else {
                    Text(lines.joined(separator: "\n"))
                        .macText(.item)
                        .foregroundStyle(MacPalette.ink)
                        .textSelection(.enabled)
                }
                if let missing = ContactsWords.missing(contact.missingAddress), !lines.isEmpty {
                    Text(missing)
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink2)
                }
                if let day = contact.verifiedDay {
                    Text(ContactsWords.addressChecked(day))
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink2)
                }
                HStack(spacing: MacSpace.xs) {
                    Button("Copy address check") { copy(ContactsWords.addressCheck(contact), "Copied the address check") }
                        .buttonStyle(.macHeaderSun)
                    if let line = ContactsWords.addressLine(contact) {
                        Button("Copy address") { copy(line, "Copied the address") }
                            .buttonStyle(.macPush)
                    }
                }
                .padding(.top, MacSpace.xxs)
            }

            card("About them") {
                line("Greeting", contact.greeting)
                line("Who's in it", contact.members)
                // A click calls or writes; right-click copies.
                link("Phone", contact.phone, ContactsWords.phoneLink(contact.phone))
                link("Email", contact.email, ContactsWords.emailLink(contact.email))
                if let person = store.entity(contact.person) {
                    HStack(alignment: .firstTextBaseline) {
                        label("In Home")
                        Button(person.name) { router.openEntity(person.id) }
                            .buttonStyle(.macTextLink)
                            .macText(.body)
                            .foregroundStyle(MacPalette.ink)
                            .underline()
                    }
                }
                if !contact.tags.isEmpty {
                    HStack(alignment: .firstTextBaseline) {
                        label("Tags")
                        Text(contact.tags.map(ContactsWords.tag).joined(separator: ", "))
                            .macText(.body)
                            .foregroundStyle(MacPalette.ink)
                    }
                }
                line("Notes", contact.notes)
            }

            // This year's card, switched on the page itself, as in the list.
            if canChange {
                let thisYear = thisYearsCard
                card(ContactsWords.thisYearsCard(year)) {
                    HStack(spacing: MacSpace.l) {
                        cardBox("On the list", on: thisYear?.include == true) { on in Task { await setCard(.onList, on: on, card: thisYear) } }
                        cardBox("Sent", on: thisYear?.sentOn != nil) { on in Task { await setCard(.sent, on: on, card: thisYear) } }
                        cardBox("Received", on: thisYear?.receivedOn != nil) { on in Task { await setCard(.received, on: on, card: thisYear) } }
                    }
                }
            }

            if !contact.cardYears.isEmpty {
                card("Holiday cards") {
                    ForEach(contact.cardYears, id: \.year) { y in
                        HStack(alignment: .firstTextBaseline) {
                            label(y.year)
                            Text(ContactsWords.cardLine(y))
                                .macText(.body)
                                .foregroundStyle(MacPalette.ink)
                        }
                    }
                }
            }
            }
            .frame(maxWidth: 620, alignment: .leading)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func setCard(_ what: CardToggle, on: Bool, card: CardYear?) async {
        let id = contact.id, y = year
        let change = CardYearChange.toggle(what, on: on, card: card, today: store.today)
        do {
            _ = try await store.change { try await $0.setCardYear(id, year: y, change) }
        } catch {
            router.showToast(ContactsWords.saveFailed(error))
        }
    }

    /// A phone number or email that opens FaceTime or Mail when clicked, when it makes one; Copy on a right-click.
    @ViewBuilder
    private func link(_ title: String, _ value: String?, _ url: URL?) -> some View {
        if let value, !value.isEmpty {
            if let url {
                HStack(alignment: .firstTextBaseline) {
                    label(title)
                    Link(value, destination: url)
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink)
                        .underline()
                        .contextMenu {
                            Button("Copy") { copy(value, "Copied") }
                        }
                        .help(url.absoluteString)
                }
            } else {
                line(title, value)
            }
        }
    }

    private func card<Content: View>(_ title: String, @ViewBuilder _ content: () -> Content) -> some View {
        MacGroup(title) {
            VStack(alignment: .leading, spacing: MacSpace.xs) {
                content()
            }
            .padding(.vertical, MacSpace.s)
        }
    }

    @ViewBuilder
    private func line(_ title: String, _ value: String?) -> some View {
        if let value, !value.isEmpty {
            HStack(alignment: .firstTextBaseline) {
                label(title)
                Text(value)
                    .macText(.body)
                    .foregroundStyle(MacPalette.ink)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    /// The columns form's label: ink 2, trailing-aligned against its value.
    private func label(_ title: String) -> some View {
        Text(title)
            .macText(.body)
            .foregroundStyle(MacPalette.ink2)
            .frame(width: 96, alignment: .trailing)
            .padding(.trailing, MacSpace.xxs)
    }

    /// One of this year's card's three checkboxes.
    private func cardBox(_ title: String, on: Bool, set: @escaping (Bool) -> Void) -> some View {
        Toggle(isOn: Binding(get: { on }, set: set)) {
            Text(title).macText(.body).foregroundStyle(MacPalette.ink)
        }
        .toggleStyle(.checkbox)
    }
}

/// Whether a sideways row of chips runs on past its leading or trailing edge, for its fade.
struct MacChipOverflow: Equatable {
    var before = false
    var after = false

    static func of(_ g: ScrollGeometry) -> MacChipOverflow {
        of(offset: g.contentOffset.x, width: g.containerSize.width, content: g.contentSize.width,
           leadingInset: g.contentInsets.leading, trailingInset: g.contentInsets.trailing)
    }

    static func of(offset: CGFloat, width: CGFloat, content: CGFloat, leadingInset: CGFloat = 0, trailingInset: CGFloat = 0) -> MacChipOverflow {
        MacChipOverflow(before: offset > -leadingInset + 1, after: offset + width < content + trailingInset - 1)
    }
}

/// This year's card on a household's page, as pills under its name: "On the list", "Sent", "Received", and what its
/// address still needs. The words are the page's own switches', so the two always agree.
enum MacContactCardPills {
    struct Pill {
        let words: String
        let symbol: String
        let colour: Color
    }

    @MainActor
    static func of(_ card: CardYear?, missing: String?) -> [Pill] {
        var pills: [Pill] = []
        if card?.include == true { pills.append(Pill(words: "On the list", symbol: "list.bullet", colour: MacPalette.ink2)) }
        if card?.sentOn != nil { pills.append(Pill(words: "Sent", symbol: "paperplane.fill", colour: MacPalette.person("blue"))) }
        if card?.receivedOn != nil { pills.append(Pill(words: "Received", symbol: "envelope.open.fill", colour: MacPalette.person("green"))) }
        if let missing { pills.append(Pill(words: missing, symbol: "exclamationmark.circle.fill", colour: MacPalette.error)) }
        return pills
    }
}
