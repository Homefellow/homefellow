import AppKit
import SwiftUI

// Household on Mac shares its areas with the iPhone and iPad. Search and a selected page
// each take the board's place, with the original query available on Back.

/// Where Home is asked to go from a sheet or a note: the row just added (to flash), No longer here (to open).
@MainActor
@Observable
final class MacHomeNav {
    static private(set) var shared = MacHomeNav()
    static func accessChanged() { shared = MacHomeNav() }
    /// The row just added, to flash; `addedCount` moves on each time.
    private(set) var added: RowID?
    private(set) var addedCount = 0
    /// The last added, to scroll to: kept after its flash, as the iPhone's HomeNav keeps it.
    private(set) var lastAdded: RowID?
    private(set) var lastArea: HouseholdArea?
    /// Moves on each time No longer here should open and come into view.
    private(set) var revealGone = 0

    func justAdded(_ id: RowID, area: HouseholdArea) {
        lastArea = area
        added = id
        lastAdded = id
        addedCount += 1
    }

    func flashed() { added = nil }

    func showGone() { revealGone += 1 }
}

extension EnvironmentValues {
    @Entry var householdAddArea: HouseholdArea? = nil
}

extension MacRouter {
    func finishHouseholdSave(_ id: RowID, note: String, entry: EntryID?, area: HouseholdArea?, lists: HomeLists) {
        guard let area else {
            openHouseholdItem(id)
            showToast(note, undo: entry)
            return
        }
        let destination = lists.area(containing: id, preferring: area)
        if destination == area { MacHomeNav.shared.justAdded(id, area: area) }
        let message = destination == area ? note : "\(note) in \(destination?.title ?? "Household")"
        showToast(message, undo: entry, link: MacToastLink(label: "Open") { [weak self] in
            self?.openHouseholdItem(id)
        })
    }
}

/// What a sheet of adding opens on.
enum MacHomeAdding: Identifiable, Hashable {
    /// The one adding sheet, on its search, its steps or a helper already named.
    case steps(AddStart, words: String = "")
    case shortcut(AddAction, subject: RowID?)

    static func suggestion(_ item: HouseholdSuggestion) -> Self {
        .shortcut(item.action, subject: item.subject)
    }
    /// Someone or a pet, with a kind already chosen when the search found one.
    case form(HomeAddition, kind: String? = nil, name: String = "")

    var id: String {
        switch self {
        case .shortcut(let action, let subject): "shortcut-\(action)-\(subject ?? "")"
        case .steps(let s, let w): "steps-\(s.rawValue)-\(w)"
        case .form(let a, let k, let n): "form-\(a)-\(k ?? "")-\(n)"
        }
    }

    /// The sheet for a type, as Home's add rows and the menus open it.
    static func of(_ type: EntityType) -> MacHomeAdding {
        switch type {
        case .person: .form(.someone)
        case .animal: .form(.pet)
        case .vehicle: .steps(.vehicle)
        case .appliance: .steps(.appliance)
        case .provider: .steps(.helper)
        }
    }
}

/// A row's second line on Home (HomeLines on the iPhone): "2019 Honda CR-V", "Carrier, in the basement",
/// "Biscuit's vet and groomer", "Cocker spaniel", "Grown-up"; a gone one's "Sold, October 3, 2026".
enum MacHomeLines {
    static func line(_ e: EntitySummary) -> String? { HomeWords.recordLine(e) }

    /// Someone in the lists by id, anywhere (gone ones too).
    static func find(_ id: RowID, in lists: HomeLists) -> EntitySummary? {
        (lists.people + lists.animals + lists.vehicles + lists.appliances + lists.providers + (lists.gone ?? [])).first { $0.id == id }
    }

    /// The family who don't live here.
    static func away(_ lists: HomeLists) -> [EntitySummary] { lists.people.filter { $0.livesHere == false } }

    /// The people who live here (or nobody has said otherwise), then the animals: Home's portraits.
    static func family(_ lists: HomeLists) -> [EntitySummary] { lists.people.filter { $0.livesHere != false } + lists.animals }

    /// No longer here: "Sold, October 3, 2026".
    static func goneLine(_ e: EntitySummary) -> String? {
        guard let left = e.left else { return nil }
        let when = left.on.flatMap(PartialDate.init).map(HomeWords.partialDate)
        return HomeWords.joinedSentence([HomeWords.reason(left), when])
    }

    /// The symbol a row draws for something at home with no picture of its own.
    static func symbol(_ e: EntitySummary, in lists: HomeLists) -> String? {
        guard e.picture == nil, lists.appliances.contains(where: { $0.id == e.id }) || e.entityType == .appliance else { return nil }
        return MacAvatarView.applianceSymbol(e.kind)
    }
}

/// Where Home's list starts, to scroll back to when Home is clicked again: the first group's heading that shows.
enum MacHomeTop {
    static func id(lists: HomeLists, canChange: Bool) -> String {
        let groups: [(String, [EntitySummary])] = [("Getting around", lists.vehicles), ("Around the house", lists.appliances), ("Who helps", lists.providers)]
        let first = groups.first { !$0.1.isEmpty || canChange }?.0 ?? "Getting around"
        return "home.group.\(first)"
    }
}

struct MacHomeView: View {
    let store: HomeStore
    @Bindable var router: MacRouter

    private var query: String { router.homeSearchText }
    @State private var questions: [GuidedQuestion] = []
    @State private var memory = HomeQuestionMemoryStore.load()
    @State private var showingLater = false
    @State private var page: EntityPage?
    @State private var loadingPage = false
    /// The page whose read last finished (found or not), so a chosen page that can't be read still shows its pane.
    @State private var pageReadFor: RowID?
    /// The page pane's width, as the window gives it.
    @State private var paneWidth: CGFloat = 0
    @State private var adding: MacHomeAdding?
    @State private var addingArea: HouseholdArea?
    @State private var pageScroll = ScrollPosition(edge: .top)
    @State private var pageOffsets: [RowID: CGFloat] = [:]
    @State private var moreQuestions = false
    @State private var goneOpen = false
    @SwiftUI.AppStorage("home.goneShownOnce") private var goneShownOnce = false
    /// Moves on each hour, so the painting turns with the household's clock while Home is open.
    @State private var hourTick = 0
    /// Moves on to put the typing in the search (⌘F).
    @State private var searchRequest = 0
    /// Moves on for ⌘F, putting the typing in the toolbar's search.
    @State private var searchFocus = 0

    private var lists: HomeLists { store.lists }
    private var canChange: Bool { !store.cannotChange }
    private var searching: Bool { !query.trimmed.isEmpty }
    private var cards: [HomeQuestionCard] { HomeQuestions.cards(questions, lists: lists) }
    /// A page chosen shows once it has been read: Home stays until then, and the page replaces it in one cut.
    private var showsPage: Bool { MacHomeShows.page(chosen: router.selectedEntityID, page: page?.id, readFor: pageReadFor) }
    private var gone: [EntitySummary] { lists.gone ?? [] }

    var body: some View {
        ZStack {
            // Keep the board's scroll and disclosures alive while visiting a record.
            board
                .opacity(searching || showsPage ? 0 : 1)
                .disabled(searching || showsPage)
                .allowsHitTesting(!searching && !showsPage)
                .accessibilityHidden(searching || showsPage)
            if searching {
                ScrollViewReader { proxy in
                    List(selection: Binding<RowID?>(get: { router.returnedHomeResult }, set: { if let id = $0 { router.openHomeResult(id) } })) {
                        MacHomeSearchResults(query: query, store: store, router: router, restore: { id in
                            proxy.scrollTo(id, anchor: .center)
                        }) { adding = $0 }
                    }
                    .scrollContentBackground(.hidden)
                }
            } else if showsPage {
                detailPane
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        // The board and a page alike stand on the paper: a page is one card on it, as a list or a household is.
        .background(MacPalette.paper)
        .navigationTitle(page.flatMap { _ in showsPage ? page?.name : nil } ?? "Home")
        // On the board the household's name in the header is the title.
        .modifier(MacHidesToolbarTitle(hidden: !showsPage))
        .toolbar {
            if showsPage || searching {
                ToolbarItem(placement: .navigation) {
                    Button {
                        if searching {
                            router.homeSearchText = ""
                        } else {
                            router.backFromHomePage()
                        }
                    } label: { Image(systemName: "chevron.left") }
                    .keyboardShortcut("[", modifiers: .command)
                    .help(backLabel + " (⌘[)")
                    .accessibilityLabel(backLabel)
                }
            }
        }
        .macToolbarSearch(text: $router.homeSearchText, prompt: HomeSearch.prompt(store.household?.name),
                          width: .of(router.tier, crowded: showsPage, inspecting: router.paneOpen), focusRequest: searchFocus)
        .background {
            Button("") { searchFocus += 1 }
                .keyboardShortcut("f", modifiers: .command)
                .opacity(0).frame(width: 0, height: 0).accessibilityHidden(true)
        }
        .task(id: "\(router.selectedEntityID ?? "")-\(store.revision)-\(store.today)") {
            await loadSelectedPage()
        }
        // Ask about a page belongs to that page: leaving it (Back, another page) closes it.
        .onChange(of: router.homeVisits) { previous, visits in
            if visits.count < previous.count && searching { searchFocus += 1 }
            let ids = Set(visits.map(\.id))
            pageOffsets = pageOffsets.filter { ids.contains($0.key) }
        }
        .onChange(of: router.selectedEntityID) { _, _ in
            if case .ask = router.inspected { router.inspect(nil) }
        }
        .task(id: store.revision) { await loadQuestions() }
        .task {
            // To the top of the household's next hour, then turn the painting.
            while !Task.isCancelled {
                var c = Calendar(identifier: .gregorian)
                c.timeZone = store.zone
                let next = c.nextDate(after: .now, matching: DateComponents(minute: 0, second: 1), matchingPolicy: .nextTime) ?? .now.addingTimeInterval(3600)
                try? await Task.sleep(for: .seconds(max(1, next.timeIntervalSinceNow)))
                hourTick += 1
            }
        }
        // The first time something is in No longer here, the folded group opens by itself.
        .onChange(of: gone.isEmpty, initial: true) { _, empty in
            if !empty, !goneShownOnce { goneShownOnce = true; goneOpen = true }
        }
        .onChange(of: MacHomeNav.shared.revealGone) { _, _ in
            router.homeSearchText = ""
            goneOpen = true
        }
        .sheet(item: $adding, onDismiss: { addingArea = nil }) { a in
            MacAddSheetHost(adding: a, store: store, router: router)
                .environment(\.householdAddArea, addingArea)
        }
        .onChange(of: store.accessGeneration) { _, _ in
            moreQuestions = false
            questions = []
        }
        .sheet(isPresented: $moreQuestions) {
            MacMoreQuestionsSheet(cards: cards, store: store, router: router) { card in
                answered(card)
            } add: { a in
                moreQuestions = false
                adding = a
            }
        }
    }

    // MARK: The board (docs/app.md, "The layouts": Home is a board too)

    /// The family portraits and area panels share the available width.
    private var board: some View {
        GeometryReader { outer in
            // No wider than a page goes; in a window that is, the board stands in its middle.
            let boardWidth = min(router.placeWidth(measured: outer.size.width), MacPage.widest + 2 * MacPage.margin)
            let columns = MacHomeBoard.columns(width: boardWidth)
            ScrollViewReader { proxy in
                ScrollView {
                    VStack(alignment: .leading, spacing: MacPage.gutter) {
                        // The household's name in Gloock, and the one sun: Add.
                        MacPageHeader(store.household?.name ?? "Home", subtitle: "Search by name, room or model with ⌘F") {
                            if canChange {
                                Button { adding = .steps(.search) } label: { MacHeaderLabel("Add") }
                                    .buttonStyle(.macHeaderSun)
                                    .keyboardShortcut("n", modifiers: .command)
                                    .accessibilityLabel("Add to Household")
                                    .help("Add someone, a pet, a car, or something at home")
                            }
                        }
                        .id("home.top")

                        // The family, face by face, each in a ring of their own colour.
                        VStack(alignment: .leading, spacing: MacSpace.s) {
                            MacCardHeading("Family")
                            portraits
                        }
                        .padding(.horizontal, MacCard.padding)
                        .padding(.top, MacSpace.s)
                        .padding(.bottom, MacCard.padding)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .macCard()

                        let areas = store.householdAreas
                        let later = HouseholdLater.groups(areas)
                        if !areas.isEmpty && areas.allSatisfy({ $0.saved.isEmpty }) {
                            Text(HouseholdArea.firstUse).macText(.body).foregroundStyle(MacPalette.ink2)
                        }
                        if !later.isEmpty {
                            MacPanel {
                                DisclosureGroup("Later (\(later.reduce(0) { $0 + $1.count }))", isExpanded: $showingLater) {
                                    ForEach(later) { group in
                                        Text(group.id.title).macText(.small).foregroundStyle(MacPalette.ink2)
                                        ForEach(group.saved) { row in
                                            Button("Open " + row.householdName) { router.selectedEntityID = row.id }
                                                .buttonStyle(.macTextLink)
                                        }
                                        ForEach(group.deferred, id: \.key) { item in
                                            Button(item.laterLabel) {
                                                addingArea = group.id
                                                adding = .suggestion(item)
                                            }.buttonStyle(.macTextLink)
                                        }
                                    }
                                }
                            }
                        }
                        MacHomeBoardGrid(columns: columns, spacing: MacTodayBoard.gutter) {
                            panelGroups(areas)
                        }
                    }
                    .macPage(sidebarShown: router.sidebarShown, foot: MacSpace.l)
                    .frame(width: boardWidth, alignment: .topLeading)
                    .frame(maxWidth: .infinity, alignment: .top)
                }
                .ignoresSafeArea(.container, edges: .top)
                .onChange(of: MacHomeNav.shared.addedCount) { _, _ in
                    guard let id = MacHomeNav.shared.lastAdded, let area = MacHomeNav.shared.lastArea else { return }
                    withAnimation { proxy.scrollTo(area.rawValue + "." + id, anchor: .center) }
                }
                .onChange(of: router.toTop[.home]) { _, _ in
                    router.homeSearchText = ""
                    withAnimation { proxy.scrollTo("home.top", anchor: .top) }
                }
                .onChange(of: MacHomeNav.shared.revealGone) { _, _ in
                    Task {
                        try? await Task.sleep(for: .milliseconds(350))
                        withAnimation { proxy.scrollTo("home.gone", anchor: .top) }
                    }
                }
            }
        }
    }

    private func boardPainting(topInset: CGFloat) -> some View {
        let _ = hourTick
        var c = Calendar(identifier: .gregorian)
        c.timeZone = store.zone
        let hour = c.component(.hour, from: .now)
        return GeometryReader { geo in
            ZStack(alignment: .topLeading) {
                MacPalette.night
                if let img = MacAssets.bundledImage(named: MacAssets.bannerPainting(hour: hour)) {
                    let f = MacTodayPainting.frame(image: img.size, in: geo.size, topInset: topInset)
                    Image(nsImage: img).resizable().frame(width: f.width, height: f.height).offset(x: f.minX, y: f.minY)
                }
                Text(store.household?.name ?? "Home")
                    .macText(.display)
                    .foregroundStyle(MacPalette.cream)
                    .shadow(color: MacPalette.night.opacity(0.55), radius: 6)
                    .lineLimit(1)
                    .padding(.leading, MacSpace.l)
                    .padding(.top, topInset + MacSpace.m)
                    .accessibilityAddTraits(.isHeader)
            }
        }
        .clipped()
    }

    /// The family in a row at the top of the sheet, below the painting (as on iPad and Android): each portrait with
    /// its name under it, 84 pt, spread across the sheet in equal shares while they fit, the row scrolling only once
    /// the family outgrows the width.
    private var portraits: some View {
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .top, spacing: 0) {
                Group {
                    ForEach(MacHomeLines.family(lists)) { e in portrait(e) }
                    if canChange { addCircle }
                }
                .frame(minWidth: MacHomeBoard.portraitShare.min, maxWidth: MacHomeBoard.portraitShare.max)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: MacHomeBoard.portraitShare.min,
                                                    maximum: MacHomeBoard.portraitShare.max), alignment: .top)],
                      alignment: .leading, spacing: MacSpace.m) {
                ForEach(MacHomeLines.family(lists)) { e in portrait(e) }
                if canChange { addCircle }
            }
        }
    }

    /// The groups as panels, each ending in its add row.
    @ViewBuilder private func panelGroups(_ areas: [HouseholdAreaContent]) -> some View {
        ForEach(areas) { content in
            MacHouseholdArea(content: content, store: store, add: {
                addingArea = content.id
                adding = $0
            }, open: { router.selectedEntityID = $0 })
        }
        let away = MacHomeLines.away(lists)
        if !away.isEmpty {
            MacPanel("Family who don't live here") {
                ForEach(away) { e in boardRow(e, line: MacHomeLines.line(e)) }
            }
        }
        if !gone.isEmpty {
            MacPanel("No longer here") {
                Button(goneOpen ? "Hide" : "Show") { withAnimation { goneOpen.toggle() } }
                    .buttonStyle(.macTextLink).macText(.small).foregroundStyle(MacPalette.ink2)
            } content: {
                if goneOpen {
                    ForEach(gone) { g in boardRow(g, line: MacHomeLines.goneLine(g)) }
                }
            }
            .id("home.gone")
        }
        if canChange, !cards.isEmpty {
            MacPanel {
                Button { moreQuestions = true } label: {
                    HStack {
                        Text("More questions").macText(.item).foregroundStyle(MacPalette.ink)
                        Spacer()
                        Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3)
                    }
                    .frame(minHeight: 28)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover)
            }
        }
    }

    private func boardRow(_ e: EntitySummary, line: String?) -> some View {
        Button { router.selectedEntityID = e.id } label: {
            HStack {
                MacHomeRow(store: store, entity: e, line: line, symbol: MacHomeLines.symbol(e, in: lists))
                Spacer(minLength: 0)
                Image(systemName: "chevron.right").font(.system(size: 10, weight: .semibold)).foregroundStyle(MacPalette.ink3)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.macRowHover)
        .macRow(6)
        .id(e.id)
    }

    // MARK: The list

    private var listPane: some View {
        VStack(spacing: 0) {
            searchField
                .padding(MacSpace.s)
            MacHairline()
            if !searching {
                familyHeader
            }
            ScrollViewReader { proxy in
                List(selection: Binding(get: { router.selectedEntityID }, set: { router.selectedEntityID = $0 })) {
                    if searching {
                        MacHomeSearchResults(query: query, store: store, router: router) { adding = $0 }
                    } else {
                        if store.connection == .notConnected {
                            Label("Not connected. Your changes will go out when you're back.", systemImage: "wifi.slash")
                                .macText(.small)
                                .foregroundStyle(MacPalette.ink2)
                        }
                        groups
                    }
                }
                .listStyle(.sidebar)
                .scrollContentBackground(.hidden)
                .onChange(of: MacHomeNav.shared.addedCount) { _, _ in
                    guard let id = MacHomeNav.shared.lastAdded else { return }
                    Task {
                        try? await Task.sleep(for: .milliseconds(380))
                        withAnimation { proxy.scrollTo(id, anchor: .center) }
                    }
                }
                .onChange(of: MacHomeNav.shared.revealGone) { _, _ in
                    Task {
                        try? await Task.sleep(for: .milliseconds(350))
                        withAnimation { proxy.scrollTo("home.gone", anchor: .top) }
                    }
                }
                // Home clicked again in the sidebar: the chosen page goes back to Home's first (as the iPhone pops its
                // page), the search empties, and the list goes back to its top.
                .onChange(of: router.toTop[.home]) { _, _ in
                    router.homeSearchText = ""
                    router.selectedEntityID = MacHomeLines.family(lists).first?.id ?? (lists.vehicles + lists.appliances + lists.providers).first?.id
                    withAnimation { proxy.scrollTo(MacHomeTop.id(lists: lists, canChange: canChange), anchor: .top) }
                }
            }
        }
        .background(MacPalette.paper)
    }

    /// The Mac's own search field (its magnifier, clear button, Escape and focus ring); ⌘F reaches it from anywhere
    /// on Home.
    private var searchField: some View {
        MacSearchField(text: $router.homeSearchText, prompt: HomeSearch.prompt(store.household?.name), focusRequest: searchRequest)
            .background {
                Button("") { searchRequest += 1 }
                    .keyboardShortcut("f", modifiers: .command)
                    .opacity(0)
                    .frame(width: 0, height: 0)
                    .accessibilityHidden(true)
            }
    }

    /// The hour's painting, the household's name on its sky, and the family standing on its lower edge.
    private var familyHeader: some View {
        let _ = hourTick
        var c = Calendar(identifier: .gregorian)
        c.timeZone = store.zone
        let hour = c.component(.hour, from: .now)
        return ZStack(alignment: .topLeading) {
            Group {
                if let img = MacAssets.bundledImage(named: MacAssets.bannerPainting(hour: hour)) {
                    Image(nsImage: img).resizable().scaledToFill()
                } else {
                    MacPalette.night
                }
            }
            .frame(height: 112)
            .frame(maxWidth: .infinity)
            .clipped()
            .overlay(alignment: .top) {
                LinearGradient(colors: [MacPalette.night.opacity(0.45), MacPalette.night.opacity(0)], startPoint: .top, endPoint: .bottom)
                    .frame(height: 56)
            }
            .accessibilityHidden(true)

            // On the sky, in Onest: the page beside it holds the screen's one Gloock.
            Text(store.household?.name ?? "Home")
                .macText(.lead)
                .foregroundStyle(MacPalette.cream)
                .lineLimit(1)
                .padding(.horizontal, MacSpace.m)
                .padding(.top, MacSpace.s)
                .accessibilityAddTraits(.isHeader)
        }
        .frame(height: 112)
        .overlay(alignment: .bottom) {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: MacSpace.s) {
                    ForEach(MacHomeLines.family(lists)) { e in portrait(e) }
                    if canChange { addCircle }
                }
                .padding(.horizontal, MacSpace.m)
            }
            .offset(y: 46)
        }
        .padding(.bottom, 58)
        .background(MacPalette.paper)
        .overlay(alignment: .bottom) { MacHairline() }
    }

    private func portrait(_ e: EntitySummary) -> some View {
        let chosen = router.selectedEntityID == e.id
        return Button { router.selectedEntityID = e.id } label: {
            VStack(spacing: MacSpace.xs) {
                // Their face in a ring of their own colour (the colour their events and chores carry), a breath of
                // the card's white between the two.
                MacAvatarView(store: store, id: e.id, name: e.name, picture: e.picture, size: MacHomeBoard.portrait)
                    .padding(4)
                    .overlay(Circle().strokeBorder(chosen ? MacPalette.ink : e.colour.map { MacPalette.person($0) } ?? MacPalette.hairline,
                                                   lineWidth: e.colour == nil && !chosen ? 1 : 2))
                Text(e.name)
                    .macText(.item)
                    .foregroundStyle(MacPalette.ink)
                    .lineLimit(1)
                    .frame(maxWidth: MacHomeBoard.portrait + 16)
            }
        }
        .buttonStyle(.macFaceHover)
        .accessibilityLabel(e.name)
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }

    private var addCircle: some View {
        Menu {
            Button(HomeAddition.someone.menuTitle) { adding = .form(.someone) }
            Button(HomeAddition.pet.menuTitle) { adding = .form(.pet) }
        } label: {
            VStack(spacing: MacSpace.xs) {
                ZStack {
                    Circle().fill(MacPalette.paper.opacity(0.6))
                    Circle().strokeBorder(MacPalette.ink.opacity(0.3), style: StrokeStyle(lineWidth: 1.5, dash: [4, 4]))
                    Image(systemName: "plus").font(.system(size: 22, weight: .medium)).foregroundStyle(MacPalette.ink2)
                }
                .frame(width: MacHomeBoard.portrait, height: MacHomeBoard.portrait)
                .padding(4)
                Text("Person or pet").macText(.item).foregroundStyle(MacPalette.ink2)
            }
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden).tint(.primary)
        .fixedSize()
        .macHover(.face)
        .accessibilityLabel("Person or pet")
    }

    @ViewBuilder private var groups: some View {
        group("Getting around", lists.vehicles, add: "Add a car or bike", .steps(.vehicle))
        group("Around the house", lists.appliances, add: "Add something at home", .steps(.appliance))
        group("Who helps", lists.providers, add: "Add someone who helps", .steps(.helper))
        let away = MacHomeLines.away(lists)
        if !away.isEmpty {
            Section("Family who don't live here") {
                ForEach(away) { e in row(e, line: MacHomeLines.line(e)) }
            }
        }
        if !gone.isEmpty {
            Section(isExpanded: $goneOpen) {
                ForEach(gone) { g in row(g, line: MacHomeLines.goneLine(g)) }
            } header: {
                Text("No longer here").id("home.gone")
            }
        }
        if canChange, !cards.isEmpty {
            Section {
                Button { moreQuestions = true } label: {
                    HStack {
                        Text("More questions").macText(.item).foregroundStyle(MacPalette.ink)
                        Spacer()
                        Image(systemName: "chevron.right").font(.mac(.small)).foregroundStyle(MacPalette.ink3)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.macRowHover)
            }
        }
    }

    /// A group: its rows, then its add row (a group with nothing in it is just its add row; on a Mac that can't
    /// change anything, an empty group isn't shown).
    @ViewBuilder private func group(_ heading: String, _ rows: [EntitySummary], add: String, _ adds: MacHomeAdding) -> some View {
        if !rows.isEmpty || canChange {
            Section {
                ForEach(rows) { e in row(e, line: MacHomeLines.line(e)) }
                if canChange {
                    Button { adding = adds } label: {
                        Label(add, systemImage: "plus")
                            .macText(.item)
                            .foregroundStyle(MacPalette.ink)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.macRowHover)
                }
            } header: {
                // Each group's heading is a place to scroll to (the first is Home's top, below the family).
                Text(heading).id("home.group.\(heading)").accessibilityAddTraits(.isHeader)
            }
        }
    }

    private func row(_ e: EntitySummary, line: String?) -> some View {
        MacHomeRow(store: store, entity: e, line: line, symbol: MacHomeLines.symbol(e, in: lists))
            .tag(e.id)
            .id(e.id)
    }

    // MARK: The page

    private var backLabel: String {
        if !searching && router.homeResultsQuery != nil { return "Back to results" }
        let previous = searching ? router.selectedEntityID : router.previousHomeID
        if let previous, let row = MacHomeLines.find(previous, in: lists) { return "Back to " + row.name }
        return "Back to Household"
    }

    private var detailPane: some View {
        VStack(spacing: 0) {

            ScrollView {
                // A page is about its one subject (Home's questions stay on Home's board): one card on the paper,
                // its picture's wash across the card's head.
                VStack(alignment: .leading, spacing: MacSpace.xl) {
                    if let page {
                        MacEntityPage(page: page, store: store, router: router) {
                            await loadSelectedPage()
                        } add: { a in
                            adding = a
                        }
                        .id(page.id)
                        .disabled(page.id != router.selectedEntityID)
                    } else if !loadingPage {
                        // While a page is on its way the last one stays; this is only when nothing is chosen.
                        Button("Couldn’t load this page. Try again") { Task { await loadSelectedPage() } }
                            .macText(.lead)
                            .foregroundStyle(MacPalette.ink2)
                            .frame(maxWidth: .infinity, minHeight: 320)
                    }
                }
                .padding(.horizontal, MacSpace.xl)
                .padding(.top, MacSpace.l)
                .padding(.bottom, MacSpace.xl)
                .frame(maxWidth: .infinity, alignment: .leading)
                .macCard(clips: true)
                // The card is as wide as a page goes and no wider (its two columns and its own room), in the middle
                // of a place that is: never a card run across a wide window with its page in one corner.
                .frame(maxWidth: MacPageLayout.maxWidth + 2 * MacSpace.xl)
                .frame(maxWidth: .infinity)
                .padding(.horizontal, MacPage.margin)
                .padding(.top, MacSpace.xs)
                .padding(.bottom, MacSpace.l)
            }
            .scrollPosition($pageScroll)
            .onScrollGeometryChange(for: CGFloat.self) { geometry in
                max(0, geometry.contentOffset.y + geometry.contentInsets.top)
            } action: { _, offset in
                if let id = page?.id, id == router.selectedEntityID { pageOffsets[id] = offset }
            }
            .onChange(of: page?.id, initial: true) { _, id in
                if let id { pageScroll.scrollTo(y: pageOffsets[id] ?? 0) }
            }
            // The page's room, from the scroll view (which the window sizes), not from the page (which two columns
            // would widen): a page never holds the pane wider than the window.
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { paneWidth = $0 }
            .environment(\.macPageWidth, paneWidth > 0 ? paneWidth - 2 * MacPage.margin - 2 * MacSpace.xl : nil)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    // MARK: Reading

    private func loadQuestions() async {
        memory = HomeQuestionMemoryStore.load()
        questions = (try? await store.read { try await $0.guidedQuestions(limit: 20) }) ?? questions
    }

    private func loadSelectedPage() async {
        guard let id = router.selectedEntityID else {
            page = nil
            pageReadFor = nil
            loadingPage = false
            return
        }
        loadingPage = true
        let revision = store.revision
        do {
            let loaded = try await store.read { [today = store.today] in try await $0.entityPage(id, today: today) }
            guard !Task.isCancelled, router.selectedEntityID == id, revision == store.revision else { return }
            page = loaded
        } catch let refusal as CoreRefusal where refusal.code == .notThere || refusal.code == .rowNotThere || refusal.code == .noEntity {
            guard !Task.isCancelled, router.selectedEntityID == id, revision == store.revision else { return }
            router.removeHomePages([id])
            return
        } catch {
            guard !Task.isCancelled, router.selectedEntityID == id, revision == store.revision else { return }
            if page?.id != id { page = nil }
        }
        loadingPage = false
        pageReadFor = id
    }

    // MARK: Questions

    private func answered(_ card: HomeQuestionCard) {
        memory.answered(card.id, today: store.today)
        HomeQuestionMemoryStore.save(memory)
        Task { await loadQuestions() }
    }
}

/// One of Home's rows: its 28 pt picture, its name and its second line; its ground flashes sun pale when it's the
/// one just added (docs/app.md, "Motion": 1.7 s, held for the first quarter).
struct MacHomeRow: View {
    let store: HomeStore
    let entity: EntitySummary
    let line: String?
    var symbol: String? = nil

    @State private var lit = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        HStack(spacing: MacSpace.s) {
            MacAvatarView(store: store, id: entity.id, name: entity.name, picture: entity.picture, size: 28, symbol: symbol)
            VStack(alignment: .leading, spacing: 1) {
                Text(entity.name)
                    .macText(.item)
                    .foregroundStyle(MacPalette.ink)
                    .fixedSize(horizontal: false, vertical: true)
                if let line, !line.isEmpty {
                    Text(line)
                        .macText(.body)
                        .foregroundStyle(MacPalette.ink2)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
        }
        .padding(.vertical, 2)
        .background(MacPalette.sunPale.opacity(lit ? 1 : 0).padding(-4))
        .onAppear(perform: play)
        .onChange(of: MacHomeNav.shared.addedCount) { _, _ in play() }
        .accessibilityElement(children: .combine)
    }

    private func play() {
        guard MacHomeNav.shared.added == entity.id else { return }
        MacHomeNav.shared.flashed()
        let hold = reduceMotion ? 0.2 : 1.7 / 4
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
            lit = true
            DispatchQueue.main.asyncAfter(deadline: .now() + hold) {
                withAnimation(reduceMotion ? .easeOut(duration: 0.2) : .easeOut(duration: 1.7 * 3 / 4)) { lit = false }
            }
        }
    }
}

// MARK: Search

/// Search results: anyone and anything by any of their names (the core's search), and to-dos and events by title.
struct MacHomeSearchResults: View {
    let query: String
    let store: HomeStore
    @Bindable var router: MacRouter
    var restore: ((RowID) -> Void)? = nil
    let add: (MacHomeAdding) -> Void

    @State private var lookup: HouseholdLookup?
    @State private var retry = 0
    @State private var event: EventView?
    /// A number this Mac couldn't call: offered to copy, as the iPhone does.
    @State private var cantCall: String?

    var body: some View {
        let request = HouseholdLookup.Request(query: query, revision: store.revision, retry: retry)
        let result = lookup?.current(request)
        let found = result?.found ?? []
        let todos = result?.todos ?? []
        let events = result?.events ?? []
        Group {
            Color.clear.frame(height: 0)
                .task(id: request) {
                    await HouseholdLookup.load(request, store: store, includeAgenda: true) { lookup = $0 }
                }
                .onChange(of: found.contains(where: { $0.id == router.returnedHomeResult })) { _, ready in
                    if ready, let id = router.returnedHomeResult { restore?(id) }
                }
                .confirmationDialog(cantCall ?? "", isPresented: Binding(get: { cantCall != nil }, set: { if !$0 { cantCall = nil } }),
                                    titleVisibility: .visible, presenting: cantCall) { n in
                    Button("Copy") { MacContactActions.copy(n) }
                    Button("Cancel", role: .cancel) {}
                } message: { _ in
                    Text(MacContactActions.cantOpen("phone"))
                }
                .sheet(item: Binding(get: { event.map(EventSheetBox.init) }, set: { if $0 == nil { event = nil } })) { box in
                    MacEventDetailPopover(eventView: box.eventView, store: store, router: router) { event = nil }
                }
            if !found.isEmpty {
                Section {
                    ForEach(found) { f in
                        let e = MacHomeLines.find(f.id, in: store.lists)
                        HStack(spacing: MacSpace.s) {
                            MacAvatarView(store: store, id: f.id, name: f.name, picture: e?.picture, size: 28,
                                          symbol: e.flatMap { MacHomeLines.symbol($0, in: store.lists) })
                            VStack(alignment: .leading, spacing: 1) {
                                Text(f.name).macText(.item).foregroundStyle(MacPalette.ink)
                                if let line = HomeSearch.line(f, kindLabel: e.flatMap(MacHomeLines.line), location: e?.location) {
                                    Text(line).macText(.body).foregroundStyle(MacPalette.ink2).lineLimit(1)
                                }
                            }
                        }
                        .tag(f.id)
                        .id(f.id)
                        .contentShape(Rectangle())
                        .onTapGesture { router.openHomeResult(f.id) }
                        .accessibilityElement(children: .combine)
                        .accessibilityAddTraits(.isButton)
                        .accessibilityAction { router.openHomeResult(f.id) }
                        if let phone = result?.phones[f.id] {
                            // The number under its provider: a click calls (through the iPhone or FaceTime), or
                            // where nothing can, it's copied.
                            Button {
                                if !MacContactActions.open("phone", phone) { cantCall = phone }
                            } label: {
                                Label(phone, systemImage: "phone.fill")
                                    .macText(.item)
                                    .foregroundStyle(MacPalette.ink)
                                    .monospacedDigit()
                            }
                            .buttonStyle(.macTextLink)
                            .accessibilityLabel("Call \(f.name), \(phone)")
                            .contextMenu { Button("Copy") { MacContactActions.copy(phone) } }
                            .padding(.leading, 40)
                        }
                    }
                }
            }
            if !todos.isEmpty {
                Section("To-dos") {
                    ForEach(todos) { t in
                        Button { router.openTodo(t.id) } label: {
                            VStack(alignment: .leading, spacing: 1) {
                                Text(t.title).macText(.item).foregroundStyle(MacPalette.ink)
                                if let line = Wording.todoLine(t, today: store.today) {
                                    Text(line).macText(.body).foregroundStyle(MacPalette.ink2)
                                }
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.macRowHover)
                    }
                }
            }
            if !events.isEmpty {
                Section("Events") {
                    ForEach(events) { e in
                        Button {
                            Task { event = try? await store.read { try await $0.event(e.event, occurrence: e.occurrence) } }
                        } label: {
                            VStack(alignment: .leading, spacing: 1) {
                                Text(e.title ?? "").macText(.item).foregroundStyle(MacPalette.ink)
                                Text(HomeSearch.when(e, today: store.today)).macText(.body).foregroundStyle(MacPalette.ink2).monospacedDigit()
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.macRowHover)
                    }
                }
            }
            if let result, result.failed || result.partial {
                Button {
                    retry += 1
                } label: {
                    Label(result.failed ? "Couldn’t search saved items. Try again" : "Some calendar results are missing. Try again",
                          systemImage: "arrow.clockwise")
                }
            }
            let additions = store.cannotChange || result == nil ? [] : Array(AddSearch.kinds(query).prefix(4))
            if !additions.isEmpty {
                Section("Add new") {
                    ForEach(additions) { result in
                        Button {
                            switch result.action {
                            case .form(let kind, let preset): add(.form(kind, kind: preset))
                            case .open(let id): router.openHomeResult(id)
                            case .airFilter: add(.suggestion(.airFilter))
                            default: add(.shortcut(result.action, subject: nil))
                            }
                        } label: {
                            Label(result.title + " · " + result.detail, systemImage: "plus")
                        }.buttonStyle(.macRowHover)
                    }
                }
            }
            if additions.isEmpty, found.isEmpty, todos.isEmpty, events.isEmpty,
               let result, result.complete, !result.failed, !result.partial {
                Text(HomeSearch.nothing(query))
                    .macText(.lead)
                    .foregroundStyle(MacPalette.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

/// What a contact detail's click does on a Mac: a phone number calls (through the iPhone or FaceTime), an email
/// opens a new message, a website the browser, an address Maps. Where nothing opens it, it's copied and said so.
@MainActor
enum MacContactActions {
    /// Opens it; false when nothing on this Mac can (the caller then offers Copy, and says so).
    @discardableResult
    static func open(_ id: String, _ raw: String) -> Bool {
        guard let url = HomeContact.url(id, raw), canOpen(url) else { return false }
        NSWorkspace.shared.open(url)
        return true
    }

    static func canOpen(_ url: URL) -> Bool { NSWorkspace.shared.urlForApplication(toOpen: url) != nil }

    /// What's said when this Mac can't do what a click on a contact detail does.
    static func cantOpen(_ id: String) -> String {
        switch id {
        case "phone": "This Mac can't place the call."
        case "email": "This Mac has no mail app to write it."
        case "address": "This Mac can't open Maps."
        default: "This Mac can't open it."
        }
    }

    /// Opens a text message to a phone number in Messages; false when nothing on this Mac can.
    @discardableResult
    static func message(_ phone: String) -> Bool {
        let digits = phone.filter { $0.isNumber || $0 == "+" }
        guard !digits.isEmpty, let url = URL(string: "sms:" + digits), canOpen(url) else { return false }
        NSWorkspace.shared.open(url)
        return true
    }

    static func copy(_ s: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(s, forType: .string)
    }
}

/// Home's board (docs/app.md, "The layouts"): the painting, the portraits in a row at the top of the sheet, and panels
/// at least 280 pt wide, three across where there's room, two, or one.
enum MacHomeBoard {
    static let paintingHeight: CGFloat = 230
    /// A portrait on the board (docs/app.md section 14: 84 pt on a board).
    static let portrait: CGFloat = 84
    /// Each portrait's share of the row while the family fits across: room for its name, and no wider than 176, so
    /// a family of five or six runs the card's width in a new window and most of it in a wide one.
    static let portraitShare: (min: CGFloat, max: CGFloat) = (portrait + MacSpace.m, 176)
    /// The sheet's edge to the top of the portraits' row: the portraits sit in the sheet, clear of the painting.
    static let portraitsTop: CGFloat = MacSpace.m
    static let minPanel: CGFloat = 280

    static func columns(width: CGFloat) -> Int {
        let inner = width - MacTodayBoard.margin * 2
        let fits = Int((inner + MacTodayBoard.gutter) / (minPanel + MacTodayBoard.gutter))
        return max(1, min(3, fits))
    }
}

/// Whether Home shows a chosen page: once a page has been read for it (the last page read stays while the next is on
/// its way), never the empty "Choose someone…" pane for the moment between a click and its page.
enum MacHomeShows {
    static func page(chosen: RowID?, page: RowID?, readFor: RowID?) -> Bool {
        guard let chosen else { return false }
        return page != nil || readFor == chosen
    }
}

/// Panels in columns, filled left to right and top to bottom (a short panel never leaves a hole under it: each
/// column stacks its own). Each panel is its content's height: a column ends where its last panel's rows end, never
/// a panel stretched over empty paper to meet its neighbours.
struct MacHomeBoardGrid<Content: View>: View {
    let columns: Int
    let spacing: CGFloat
    @ViewBuilder var content: Content

    var body: some View {
        MacMasonry(columns: columns, spacing: spacing) { content }
    }
}

/// Keep every area in the same column when the family shows suggestions or adds a record.
struct MacMasonry: Layout {
    let columns: Int
    let spacing: CGFloat

    static func place(_ heights: [CGFloat], columns: Int, spacing: CGFloat) -> (column: [Int], y: [CGFloat], height: CGFloat) {
        let n = max(1, columns)
        var tops = Array(repeating: CGFloat(0), count: n)
        var column: [Int] = [], ys: [CGFloat] = []
        for (i, h) in heights.enumerated() {
            let c = i % n
            column.append(c)
            ys.append(tops[c])
            tops[c] += h + spacing
        }
        return (column, ys, max(0, (tops.max() ?? 0) - spacing))
    }

    /// The columns the panels take: four panels sit two by two, never three across with one alone under the first
    /// (docs/app.md, Home).
    static func columns(_ columns: Int, panels: Int) -> Int {
        columns == 3 && panels == 4 ? 2 : max(1, columns)
    }

    private func width(_ total: CGFloat, columns n: Int) -> CGFloat {
        max(0, (total - spacing * CGFloat(n - 1)) / CGFloat(n))
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let total = proposal.width ?? 900
        let n = Self.columns(columns, panels: subviews.count)
        let w = width(total, columns: n)
        let heights = subviews.map { $0.sizeThatFits(ProposedViewSize(width: w, height: nil)).height }
        return CGSize(width: total, height: Self.place(heights, columns: n, spacing: spacing).height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let n = Self.columns(columns, panels: subviews.count)
        let w = width(bounds.width, columns: n)
        let heights = subviews.map { $0.sizeThatFits(ProposedViewSize(width: w, height: nil)).height }
        let placed = Self.place(heights, columns: n, spacing: spacing)
        for (i, s) in subviews.enumerated() {
            let x = bounds.minX + CGFloat(placed.column[i]) * (w + spacing)
            s.place(at: CGPoint(x: x, y: bounds.minY + placed.y[i]), proposal: ProposedViewSize(width: w, height: heights[i]))
        }
    }
}

/// What belongs in each of Home's groups, said by example while the group is still empty: things the adding sheet
/// itself offers, so the line never promises what Homefellow doesn't hold.
enum MacHomeHints {
    static let gettingAround = "The car, the van, the bikes."
    static let aroundTheHouse = "The furnace, the water heater, the smoke alarms, the fridge."
    static let whoHelps = "The vet, the doctor, the plumber, who the internet's with."
}

/// Keep each area's saved rows visible. Expand the suggestions in place without opening another sheet.
private struct MacHouseholdArea: View {
    let content: HouseholdAreaContent
    let store: HomeStore
    let add: (MacHomeAdding) -> Void
    let open: (RowID) -> Void
    @SwiftUI.AppStorage private var paused: Bool
    @State private var expanded = false
    @State private var showAll = false
    private var area: HouseholdArea { content.id }
    private var key: String { area.reviewKey(store.status) }
    private var progress: HouseholdProgress { store.householdReviews[key] }

    init(content: HouseholdAreaContent, store: HomeStore, add: @escaping (MacHomeAdding) -> Void, open: @escaping (RowID) -> Void) {
        self.content = content
        self.store = store
        self.add = add
        self.open = open
        _paused = SwiftUI.AppStorage(wrappedValue: false, content.id.reviewKey(store.status))
    }

    var body: some View {
        let saved = content.saved
        MacPanel(area.title) {
            if !store.cannotChange { addMenu }
        } content: {
            if saved.isEmpty {
                Text(area.art.hint).macText(.body).foregroundStyle(MacPalette.ink2)
            } else {
                Text(area.savedLabel(saved)).macText(.small).foregroundStyle(MacPalette.ink2)
            }
            ForEach(saved) { row in
                HStack {
                    Button { open(row.id) } label: {
                        MacHomeRow(store: store, entity: row, line: MacHomeLines.line(row), symbol: MacHomeLines.symbol(row, in: store.lists))
                            .frame(maxWidth: .infinity, alignment: .leading).contentShape(Rectangle())
                    }.buttonStyle(.macRowHover)
                    if !store.cannotChange {
                        let marked = content.later.saved.contains { $0.id == row.id }
                        Button {
                            store.toggleBookmark(row, in: area)
                        } label: { Image(systemName: marked ? "bookmark.fill" : "bookmark") }
                        .buttonStyle(.plain)
                        .help(marked ? "Remove from Later" : "Revisit later")
                        .accessibilityLabel(marked ? "Remove " + row.householdName + " from Later" : "Revisit " + row.householdName + " later")
                    }
                }
                .id(area.rawValue + "." + row.id)
            }
            if !store.cannotChange {
                if !content.later.deferred.isEmpty {
                    Text("Later (\(content.later.deferred.count))").macText(.small)
                    ForEach(content.later.deferred, id: \.key) { item in suggestion(item, later: true) }
                }
                if !content.suggestions.isEmpty && !paused {
                    DisclosureGroup(saved.isEmpty ? "Start with one thing" : "Suggestions", isExpanded: $expanded) {
                        let items = content.suggestions
                        ForEach(Array(items.prefix(showAll ? items.count : 3)), id: \.key) { item in
                            suggestion(item, later: false)
                        }
                        if !showAll && items.count > 3 {
                            Button("Show all suggestions") { showAll = true }.buttonStyle(.macTextLink)
                        }
                        Button("Hide suggestions") { paused = true }.buttonStyle(.macTextLink)
                    }
                } else if paused {
                    Button("Show suggestions") { paused = false; expanded = true }.buttonStyle(.macTextLink)
                }
                if content.showFilter {
                    Button("Air filter") { add(.suggestion(.airFilter)) }.buttonStyle(.macTextLink)
                }
                if !content.hidden.isEmpty {
                    Menu("Doesn’t apply (\(content.hidden.count))") {
                        ForEach(content.hidden, id: \.key) { item in Button("Restore " + item.label) { choose(nil, item) } }
                    }
                }
            }
        }
    }

    private var addMenu: some View {
        Menu {
            if area == .systems && !content.showFilter { Button("Air filter") { add(.suggestion(.airFilter)) } }
            if area == .vehicles { Button("Car or bike") { add(.steps(.vehicle)) } }
            if area == .pets { Button("Pet") { add(.form(.pet)) } }
            if area == .kitchen || area == .systems {
                ForEach(ApplianceKinds.all.filter { HouseholdArea.group(forAppliance: $0.id) == area }) { kind in
                    Button(kind.label) { add(.suggestion(.appliance(kind))) }
                }
                Button("Something else") { add(.suggestion(.appliance(ApplianceKinds.other))) }
            }
            if area == .insurance, let insurer = HelperKinds.kind("insurer") { Button("Add by company name") { add(.suggestion(.helper(insurer, nil))) } }
            ForEach(HelperKinds.all.filter { HouseholdArea.group(forJob: $0.id) == area && area != .insurance }) { kind in
                Button(kind.label) { add(.suggestion(.helper(kind, nil))) }
            }
            Button("Someone who helps") { add(.steps(.helper)) }
            Button("Browse all") { add(.steps(.search)) }
        } label: { Image(systemName: "plus") }
        .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
        .accessibilityLabel(content.addLabel).help(content.addLabel)
    }

    private func suggestion(_ item: HouseholdSuggestion, later: Bool) -> some View {
        HStack {
            Button(later ? item.laterLabel : item.prompt) { add(.suggestion(item)) }.buttonStyle(.macTextLink)
            Spacer()
            Menu {
                if later {
                    Button("Move to suggestions") { choose(nil, item) }
                } else {
                    Button("Later") { choose(.later, item) }
                }
                Button("Doesn’t apply") { choose(.hidden, item) }
            } label: { Image(systemName: "ellipsis") }
            .menuStyle(.borderlessButton).fixedSize()
            .accessibilityLabel("Options for " + item.label)
        }
    }

    private func choose(_ choice: HouseholdProgress.Choice?, _ item: HouseholdSuggestion) {
        var next = progress
        next[item] = choice
        store.householdReviews[key] = next
        if choice == nil { paused = false; expanded = true; showAll = true }
    }
}
