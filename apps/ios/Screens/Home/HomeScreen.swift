import SwiftUI

// iPhone and iPad share the same areas. The grid adapts to width and text size.

/// The band of sheet under Home's painting that the portraits stand in.
enum HomeTopBand {
    /// Sheet above the portraits' rings, and under their names.
    static let aboveRings = Space.m
    static let underNames = Space.s

    /// How much the band reaches below the painting (the sheet's corners overlap the painting by their radius), for
    /// a portrait row this tall. Checked in Tests/PolishLayoutTests.swift.
    static func below(row: CGFloat) -> CGFloat { max(0, row + aboveRings + underNames - Space.sheetCorner) }
}

struct HomeScreen: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.widthTier) private var tier
    @State private var boardWidth: CGFloat = 0
    @State private var query = ""
    @State private var searching = false
    @SwiftUI.AppStorage("home.goneShownOnce") private var goneShownOnce = false
    @State private var goneOpen = false
    @State private var questions: [GuidedQuestion] = []
    @State private var memory = HomeQuestionMemoryStore.load()
    @State private var moreQuestions = false
    @State private var showingFamily = false

    private var gone: [EntitySummary] { lists.gone ?? [] }
    private var isSearching: Bool { !query.trimmingCharacters(in: .whitespaces).isEmpty }

    private var lists: HomeLists { store.lists }
    private var household: String { store.household?.name ?? "Home" }
    private var cards: [HomeQuestionCard] { HomeQuestions.cards(questions, lists: lists) }
    private var canChange: Bool { !store.cannotChange }

    var body: some View {
        Group {
            if isSearching {
                HomeSearchResults(query: query)
            } else {
                board
            }
        }
        .navigationTitle("")
        .navigationBarTitleDisplayMode(.inline)
        .modifier(BarsFollowLook())
        .toolbarBackground(Palette.paper, for: .navigationBar)
        // `+` opens the one adding sheet on its search, the kinds under it.
        .placeToolbar(addAction: { router.present(.add(.search)) })
        // Search from the toolbar's disc: the field shows under the bar only while searching, so it never sits
        // over the household's name.
        .placeSearchable(text: $query, presented: $searching,
                         prompt: HomeSearch.prompt(household))
        .task(id: store.revision) { await load() }
        // The pages Home opens, read ahead quietly once it's still, so each slides in whole (iphone-011, ipad-010).
        .task(id: store.revision) { await PageReadAhead.read(store.lists.people.map(\.id) + store.lists.animals.map(\.id) + store.lists.vehicles.map(\.id) + store.lists.providers.map(\.id), store: store) }
        .onChange(of: store.accessGeneration) { _, _ in
            moreQuestions = false
            questions = []
        }
        .sheet(isPresented: $moreQuestions) {
            HomeMoreQuestions(cards: cards) { card in answered(card) }
        }
        .onAppear(perform: debugPlace)
        .onChange(of: router.toTop[.home]) { _, _ in
            query = ""
            searching = false
        }
        // The first time something is in No longer here, the folded group opens by itself.
        .onChange(of: gone.isEmpty, initial: true) { _, empty in
            if !empty, !goneShownOnce { goneShownOnce = true; goneOpen = true }
        }
    }

    private var board: some View {
        let margin: CGFloat = boardWidth < 620 ? 14 : boardWidth < 1000 ? 18 : 24
        return ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: Space.m) {
                    PersonalHeading(title: household, subtitle: searching ? "Try “kitchen fridge” or “mechanic”" : "Search by name, room or model")
                        .id(HomeNav.topID)
                    if store.connection == .notConnected { NotConnectedLine() }
                    if let notice = store.versionSkewNotice { VersionSkewLine(text: notice) }
                    if !family.isEmpty || canChange {
                        familyCard(width: min(boardWidth - 2 * margin, 1280))
                    }
                    if let recent = store.entity(HomeNav.shared.recent),
                       !family.contains(where: { $0.id == recent.id }), recent.livesHere != false {
                        PersonalCard(title: "Recently added") { boardRow(recent) }
                    }
                    HouseholdCatalogGrid(width: min(boardWidth - 2 * margin, 1280))
                    otherGroups
                }
                .frame(maxWidth: 1280, alignment: .leading)
                .padding(.horizontal, margin)
                .padding(.top, Space.xs)
                .padding(.bottom, Space.l)
                .frame(maxWidth: .infinity)
            }
            .contentMargins(.horizontal, 0, for: .scrollContent)
            .background(Palette.paper.ignoresSafeArea())
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { boardWidth = $0 }
            .rowsMotion(store.lists)
            .onChange(of: router.toTop[.home]) { _, _ in
                withAnimation(Motion.moving()) { proxy.scrollTo(HomeNav.topID, anchor: .top) }
            }
            .onChange(of: HomeNav.shared.revealGone) { _, _ in
                goneOpen = true
                Task {
                    try? await Task.sleep(for: .milliseconds(350))
                    withAnimation(Motion.moving()) { proxy.scrollTo(HomeNav.goneID, anchor: .top) }
                }
            }
        }
    }

    private func familyCard(width: CGFloat) -> some View {
        let size: PictureSize = tier == .compact ? .portrait : .setup
        let across = typeSize.isAccessibilitySize ? 2 : (tier == .compact
            ? PortraitRow<EmptyView>.across(width: width)
            : max(1, Int((width - 2 * (Space.margin - Space.xs)) / (size.rawValue + Space.m))))
        let overflow = family.count > across
        let expanded = overflow && showingFamily
        return VStack(alignment: .leading, spacing: Space.s) {
            HStack {
                Text("Family").font(.today(17, bold: true)).foregroundStyle(Palette.ink)
                    .accessibilityAddTraits(.isHeader)
                if overflow {
                    Spacer()
                    Button {
                        withAnimation(Motion.moving()) { showingFamily.toggle() }
                    } label: {
                        Text(expanded ? "Show less" : "Show all (\(family.count))")
                            .hfText(.small).foregroundStyle(Palette.ink)
                            .frame(minHeight: Space.tapTarget).contentShape(Rectangle())
                    }
                    .accessibilityIdentifier("household.family.all")
                    .accessibilityValue(expanded ? "Expanded" : "Collapsed")
                }
            }
            .padding(.horizontal, Space.m)
            if expanded || typeSize.isAccessibilitySize {
                let shown = expanded ? family : Array(family.prefix(across))
                LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: Space.s, alignment: .top),
                                         count: min(across, 8)), spacing: Space.s) {
                    ForEach(shown) { person in
                        Button { router.open(person.id) } label: {
                            Portrait(picture: person.picture, name: person.name, id: person.id, size: size, colour: person.colour)
                        }.buttonStyle(.padRow)
                    }
                    if canChange && (expanded || !overflow) { addCircle(size) }
                }
                .padding(.horizontal, Space.margin)
            } else {
                PortraitRow(people: family, open: { router.open($0) }, size: size) {
                    if canChange { addCircle(size) }
                }
            }
        }
        .padding(.vertical, Space.m)
        .bentoSurface()
    }

    private func boardRow(_ e: EntitySummary) -> some View {
        NavigationLink(value: Pushed.page(e.id)) {
            HStack(spacing: Space.s) {
                rowLabel(name: e.name, line: gone.contains(where: { $0.id == e.id }) ? HomeLines.goneLine(e) : HomeLines.line(e)) {
                    if lists.appliances.contains(where: { $0.id == e.id }), e.picture == nil {
                        HomeApplianceSymbol(kind: e.kind, id: e.id)
                    } else {
                        PictureView(picture: e.picture, name: e.name, id: e.id, size: .row)
                    }
                }
                // The words take the row's width before the spacer does ("Carrier, in the basement" on one line).
                .layoutPriority(1)
                Spacer(minLength: Space.xs)
                Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink3)
            }
            .padding(.vertical, Space.xxs)
            .contentShape(Rectangle())
        }
        .buttonStyle(.padRow)
        .background(HomeJustAddedGround(id: e.id, ground: .clear))
        .id(e.id)
    }

    private var family: [EntitySummary] { HomeLines.family(lists) }

    /// The portraits' Add: a quiet dashed ring with an ink +, the portraits' size, so it reads as a place for someone
    /// new rather than a missing face.
    private func addCircle(_ size: PictureSize) -> some View {
        let side = size.side(at: Portrait.pictureTypeSize(typeSize))
        return Menu {
            Button(HomeAddition.someone.menuTitle) { router.present(.addToHome(.someone)) }
            Button(HomeAddition.pet.menuTitle) { router.present(.addToHome(.pet)) }
        } label: {
            VStack(spacing: Space.xxs) {
                ZStack {
                    Circle().strokeBorder(Palette.ink.opacity(0.35), style: StrokeStyle(lineWidth: 1.5, dash: [4, 4]))
                    Image(systemName: "plus").font(.system(size: 22, weight: .medium)).foregroundStyle(Palette.ink)
                }
                // The same side as a portrait's picture.
                .frame(width: side, height: side)
                .padding(3)
                Text("Person or pet").hfText(.small).foregroundStyle(Palette.ink2)
                    .multilineTextAlignment(.center).fixedSize(horizontal: false, vertical: true)
            }
            .frame(minWidth: 72)
        }
        .accessibilityLabel("Person or pet")
    }

    // MARK: The lists

    @ViewBuilder private var otherGroups: some View {
        let away = HomeLines.away(lists)
        if !away.isEmpty {
            PersonalCard(title: "Family who don't live here") { rows(away) }
        }
        if tier == .compact && (store.showsContacts || store.showsPhotos) {
            PersonalCard {
                if store.showsContacts { appLink(ContactsWords.title, "book.closed", .contacts(ContactsRoute())) }
                if store.showsContacts && store.showsPhotos { Hairline() }
                if store.showsPhotos { appLink(PhotosWords.title, "photo.on.rectangle.angled", .photos(PhotosRoute())) }
            }
        }
        if !gone.isEmpty {
            PersonalCard {
                Button { withAnimation(Motion.moving()) { goneOpen.toggle() } } label: {
                    HStack {
                        Text("No longer here").font(.today(17, bold: true)).foregroundStyle(Palette.ink)
                        Spacer()
                        Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink2)
                            .rotationEffect(.degrees(goneOpen ? 90 : 0))
                    }
                    .frame(minHeight: Space.tapTarget)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.padRow)
                .accessibilityValue(goneOpen ? "Open" : "Folded")
                if goneOpen { rows(gone) }
            }
            .id(HomeNav.goneID)
        }
        if canChange, !cards.isEmpty {
            PersonalCard {
                Button { moreQuestions = true } label: {
                    HStack {
                        Text("More questions").hfText(.item)
                        Spacer()
                        Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink2)
                    }
                    .foregroundStyle(Palette.ink)
                    .frame(minHeight: Space.tapTarget)
                    .contentShape(Rectangle())
                }.buttonStyle(.padRow)
            }
        }
    }

    private func appLink(_ title: String, _ symbol: String, _ route: Pushed) -> some View {
        Button { router.openApp(route) } label: {
            HStack(spacing: Space.s) {
                ListIcon(icon: symbol, plain: true)
                Text(title).hfText(.item).foregroundStyle(Palette.ink)
                Spacer()
                Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(Palette.ink2)
            }
            .frame(minHeight: 52)
            .contentShape(Rectangle())
        }.buttonStyle(.padRow)
    }

    private func rows(_ entries: [EntitySummary]) -> some View {
        ForEach(entries) { entry in
            if entry.id != entries.first?.id { Hairline().padding(.leading, HomeBoardLayout.ruleInset) }
            boardRow(entry)
        }
    }

    private func rowLabel<P: View>(name: String, line: String?, @ViewBuilder picture: () -> P) -> some View {
        HStack(spacing: Space.s) {
            picture()
            VStack(alignment: .leading, spacing: 2) {
                Text(name).hfText(.item).foregroundStyle(Palette.ink)
                if let line { Text(line).hfText(.body).foregroundStyle(Palette.ink2) }
            }
        }
        .frame(minHeight: Space.tapTarget)
        .accessibilityElement(children: .combine)
    }

    // MARK: Reading

    private func load() async {
        memory = HomeQuestionMemoryStore.load()
        questions = (try? await store.read { try await $0.guidedQuestions(limit: 20) }) ?? questions
    }

    // MARK: Questions

    private func answered(_ card: HomeQuestionCard) {
        memory.answered(card.id, today: store.today)
        HomeQuestionMemoryStore.save(memory)
    }

    private func debugPlace() {
        #if DEBUG
        if HomePreview.variant != nil, store.isPreview { Task { await store.refresh() } }
        if let q = HomeDebug.search { query = q; searching = true; HomeDebug.search = nil }
        if HomeDebug.openGone { goneOpen = true }
        if HomeDebug.moreQuestions { HomeDebug.moreQuestions = false; moreQuestions = true }
        // Measuring only: `-HFPageCycle "The Honda"` opens that page from Home and goes back, four times, three
        // seconds apart (starting `-HFPageCycleAfter` seconds in, 4 if not said), with nothing touching the app (no accessibility queries), marked in frames.log.
        if let name = UserDefaults.standard.string(forKey: "HFPageCycle"), !HomeDebug.cycled {
            HomeDebug.cycled = true
            Task {
                let after = UserDefaults.standard.double(forKey: "HFPageCycleAfter")
                try? await Task.sleep(for: .seconds(after > 0 ? after : 4))
                guard let e = store.everyone.first(where: { $0.name == name }) else { return }
                if UserDefaults.standard.bool(forKey: "HFPageCycleWarmOther") {
                    FrameMeter.shared.mark("other-open")
                    router.homePath = [.todos(TodosRoute())]
                    try? await Task.sleep(for: .seconds(3))
                    router.homePath = []
                    try? await Task.sleep(for: .seconds(3))
                }
                for _ in 0..<4 {
                    FrameMeter.shared.mark("page-open")
                    router.open(e.id)
                    try? await Task.sleep(for: .seconds(3))
                    FrameMeter.shared.mark("page-back")
                    router.homePath = []
                    try? await Task.sleep(for: .seconds(3))
                }
                FrameMeter.shared.mark("cycle-done")
            }
        }
        if HomeDebug.openName != nil {
            Task {
                for _ in 0..<40 where HomeDebug.openName != nil {
                    HomeDebug.openRequestedPage(in: store, router: router)
                    if HomeDebug.openName == nil { return }
                    try? await Task.sleep(for: .milliseconds(250))
                }
            }
        }
        #endif
    }
}

/// Search results: anyone and anything by any of their names (the core's search), and to-dos and events by title.
struct HomeSearchResults: View {
    let query: String
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @State private var lookup: HouseholdLookup?
    @State private var retry = 0
    @State private var copyNumber: String?
    @Environment(\.openURL) private var openURL

    var body: some View {
        let request = HouseholdLookup.Request(query: query, revision: store.revision, retry: retry)
        let result = lookup?.current(request)
        let found = result?.found ?? []
        let todos = result?.todos ?? []
        let events = result?.events ?? []
        List {
            if !found.isEmpty {
                Section {
                    ForEach(found) { f in
                        NavigationLink(value: Pushed.page(f.id)) {
                            HStack(spacing: Space.s) {
                                let e = HomeLines.find(f.id, in: store.lists)
                                PictureView(picture: e?.picture, name: f.name, id: f.id, size: .row)
                                    .accessibilityHidden(true)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(f.name).hfText(.item).foregroundStyle(Palette.ink)
                                    if let line = HomeSearch.line(f, kindLabel: e.flatMap(HomeLines.line), location: e?.location) {
                                        Text(line).hfText(.body).foregroundStyle(Palette.ink2)
                                    }
                                }
                            }
                            .frame(minHeight: Space.tapTarget)
                        }
                        .listRowBackground(Palette.row)
                        if let phone = result?.phones[f.id], let url = HomeContact.url("phone", phone) {
                            // The number under its provider: a tap calls (or, where nothing can, offers to copy it).
                            Button {
                                openURL(url) { opened in if HomeContact.needsMenu(opened: opened) { copyNumber = phone } }
                            } label: {
                                Label { Text(phone).hfText(.item) } icon: { Image(systemName: "phone.fill") }
                                    .foregroundStyle(Palette.ink)
                                    .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                                    .contentShape(Rectangle())
                            }
                            .accessibilityLabel("Call \(f.name), \(phone)")
                            .listRowBackground(Palette.row)
                        }
                    }
                }
            }
            if !todos.isEmpty {
                Section {
                    ForEach(todos) { t in
                        Button { router.present(.todo(t.id)) } label: {
                            TodoRow(title: t.title, line: Wording.todoLine(t, today: store.today))
                        }
                        .listRowBackground(Palette.row)
                    }
                } header: { HomeGroupHeading(text: "To-dos") }
            }
            if !events.isEmpty {
                Section {
                    ForEach(events) { e in
                        Button { router.present(.event(e.event, occurrence: e.occurrence)) } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(e.title ?? "").hfText(.item).foregroundStyle(Palette.ink)
                                Text(HomeSearch.when(e, today: store.today)).hfText(.body).foregroundStyle(Palette.ink2)
                            }
                            .frame(maxWidth: .infinity, minHeight: Space.tapTarget, alignment: .leading)
                            .contentShape(Rectangle())
                        }
                        .listRowBackground(Palette.row)
                    }
                } header: { HomeGroupHeading(text: "Events") }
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
                            case .form(let adding, let kind):
                                HomeNav.shared.formKind = kind
                                router.present(.addToHome(adding))
                            case .airFilter: router.present(.airFilter)
                            case .open(let id): router.open(id)
                            default: router.present(.catalog(result.action, subject: nil))
                            }
                        } label: {
                            AddWayRow(picture: result.picture, title: result.title, detail: result.detail)
                        }
                    }
                }.listRowBackground(Palette.row)
            }
            if additions.isEmpty, found.isEmpty, todos.isEmpty, events.isEmpty,
               let result, result.complete, !result.failed, !result.partial {
                Text(HomeSearch.nothing(query)).hfText(.lead).foregroundStyle(Palette.ink)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .listRowBackground(Color.clear)
            }
        }
        .paperList()
        .scrollDismissesKeyboard(.interactively)
        .task(id: request) {
            await HouseholdLookup.load(request, store: store, includeAgenda: true) { lookup = $0 }
        }
        .confirmationDialog(copyNumber ?? "", isPresented: Binding(get: { copyNumber != nil }, set: { if !$0 { copyNumber = nil } }),
                            titleVisibility: .visible, presenting: copyNumber) { n in
            Button("Copy") { UIPasteboard.general.string = n }
            Button("Cancel", role: .cancel) {}
        }
    }
}

#if DEBUG
/// For places (HomePlaces.swift): what Home opens to once it's on screen.
@MainActor
enum HomeDebug {
    static var search: String?
    static var openName: String?

    /// Resolve the core's generated id once the lists are available. Consume the request
    /// before navigating so a later view appearance cannot reopen the same page.
    static func openRequestedPage(in store: HomeStore, router: Router) {
        guard let name = openName, let item = store.everyone.first(where: { $0.name == name }) else { return }
        openName = nil
        router.open(item.id)
        afterOpen?(item.id)
    }

    /// The page cycle for measuring has run (once a launch).
    static var cycled = false
    static var afterOpen: ((RowID) -> Void)?
    static var openGone = false
    static var moreQuestions = false
    /// A page's sheet to open once it's shown: "detail:born", "picture", "looks", "gone", "edit", "note".
    static var pageSheet: String?
    /// The add sheet's name, kind and More about, to look at them filled.
    static var addName: String?
    static var addKind: String?
    static var addMore = false
}
#endif

/// Home's board from medium width up. Checked in Tests/PolishLayoutTests.swift.
enum HomeBoardLayout {
    /// The narrowest a panel may be.
    static let narrowest: CGFloat = 260
    /// Where a rule between a panel's rows starts: past the row's picture (28) and its 12 pt gap.
    static let ruleInset: CGFloat = 28 + Space.s

    /// Three across at wide, two at medium, fewer where the panels would be narrower than `narrowest`; and one
    /// fewer where that many panels fill every column evenly and the most across wouldn't (four panels two by two,
    /// never three across with one alone under the first).
    static func columns(contentWidth: CGFloat, tier: WidthTier, panels: Int = 0) -> Int {
        let most = tier == .wide ? 3 : 2
        var n = most
        while n > 1, (contentWidth - CGFloat(n - 1) * Space.l) / CGFloat(n) < narrowest { n -= 1 }
        if n > 2, panels > n, panels % n != 0, panels % (n - 1) == 0 { n -= 1 }
        return n
    }

    /// Which column each panel goes in, given the panels' heights, in their order: the one that ends highest so far
    /// (the leading of ties), so the columns end close to one another; where each starts; and the board's height, the
    /// foot of its longest column. Each column ends where its last panel does: no panel is stretched to meet another's
    /// foot (docs/app.md, Home). A panel that shows nothing (height 0) takes no place.
    static func place(_ heights: [CGFloat], columns: Int, spacing: CGFloat) -> (column: [Int], y: [CGFloat], height: CGFloat) {
        let n = max(1, columns)
        var feet = Array(repeating: CGFloat(0), count: n)
        var used = Array(repeating: false, count: n)
        var column: [Int] = [], ys: [CGFloat] = []
        for h in heights {
            let top = { (c: Int) in used[c] ? feet[c] + spacing : 0 }
            let c = feet.indices.min { top($0) < top($1) - 0.5 || (abs(top($0) - top($1)) <= 0.5 && $0 < $1) } ?? 0
            let y = top(c)
            column.append(c)
            ys.append(y)
            guard h > 0 else { continue }
            feet[c] = y + h
            used[c] = true
        }
        return (column, ys, feet.max() ?? 0)
    }
}

/// Home's board panels as masonry (`HomeBoardLayout.place`): each under the column that ends highest, each as tall
/// as what it holds, so a column ends where its last panel does, never a panel stretched over empty paper.
struct HomeBoardMasonry: Layout {
    let columns: Int
    let spacing: CGFloat

    private func width(_ total: CGFloat) -> CGFloat {
        let n = CGFloat(max(1, columns))
        return max(0, (total - spacing * (n - 1)) / n)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let total = proposal.width ?? 700
        let w = width(total)
        let heights = subviews.map { $0.sizeThatFits(ProposedViewSize(width: w, height: nil)).height }
        return CGSize(width: total, height: HomeBoardLayout.place(heights, columns: columns, spacing: spacing).height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let w = width(bounds.width)
        let heights = subviews.map { $0.sizeThatFits(ProposedViewSize(width: w, height: nil)).height }
        let placed = HomeBoardLayout.place(heights, columns: columns, spacing: spacing)
        for (i, s) in subviews.enumerated() {
            let x = bounds.minX + CGFloat(placed.column[i]) * (w + spacing)
            s.place(at: CGPoint(x: x, y: bounds.minY + placed.y[i]), proposal: ProposedViewSize(width: w, height: heights[i]))
        }
    }
}
