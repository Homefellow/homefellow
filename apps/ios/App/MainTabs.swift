import SwiftUI

// docs/app.md, "The places": Today, Planner, Ask, Household and Apps in the iPhone's own tab bar, which stays whole with its
// labels (it doesn't shrink on scrolling) and has no badges. Settings opens as a sheet from the household's picture at the
// right of the toolbar on Today and Home, beside `+`. Pages are pushed; everything else is a sheet. From medium width up
// (an iPad) the shell is App/WideShell.swift's: the rail or bottom dock, Settings in the content area, and an event
// or a to-do in the inspector.

struct MainTabs: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router

    /// Looking through a removed phone's household: its line and Back, in the tab bar's own accessory.
    var readOnlyBack: (() -> Void)?

    @Environment(\.horizontalSizeClass) private var sizeClass
    // Changes within a width tier do not rebuild every tab while resizing the window.
    @State private var measuredTier: WidthTier = .medium
    private var tier: WidthTier { sizeClass == .regular ? max(.medium, measuredTier) : .compact }

    var body: some View {
        // The phone's tab bar on a compact width; from medium up, the iPad's own shell (App/WideShell.swift).
        Group {
            if tier == .compact {
                phoneTabs
            } else {
                WideTabs(tier: tier)
            }
        }
        .onGeometryChange(for: WidthTier.self) { WidthTier.of(width: $0.size.width) } action: { measuredTier = $0 }
        .environment(\.widthTier, tier)
        .modifier(ReadOnlyAccessory(back: readOnlyBack, compact: tier == .compact))
        .onChange(of: tier, initial: true) { _, width in
            guard sizeClass != nil else { return }
            if width == .compact { router.enterCompactLayout() }
            else { router.enterTabletLayout() }
        }
        // A direct destination can also arrive after the compact shell is already on screen.
        .onChange(of: router.place) { _, place in
            if tier == .compact, !Place.phone.contains(place) { router.enterCompactLayout() }
        }
        // From medium up, Settings fills the content area (never a sheet), and an event or a to-do opens in the
        // inspector beside what was tapped (App/WideShell.swift).
        .onChange(of: router.sheet, initial: true) { _, sheet in
            guard tier != .compact, sheet == .settings else { return }
            router.sheet = nil
            router.place = .settings
        }
        .modifier(MainTabsShared(opensBeside: tier != .compact, tier: tier))
        // The phone's status bar: light while the tab showing has its painting under the bars (App/StatusBarInk.swift).
        .onChange(of: phoneInk, initial: true) { _, ink in StatusBarInk.shared.tabs = ink }
        .onDisappear { StatusBarInk.shared.tabs = nil }
    }

    @Environment(\.colorScheme) private var colorScheme

    /// The status bar's ink the phone's tabs ask for; on a large screen the screen's own.
    private var phoneInk: UIStatusBarStyle? {
        guard tier == .compact else { return nil }
        let pages = switch router.place {
        case .today: router.todayPath.count
        case .home: router.homePath.count
        default: 0
        }
        return TabsInk.style(paintingUnder: PaintingBars.shared.paintingUnder(router.place, pages: pages), colorScheme: colorScheme)
    }

    private var phoneTabs: some View {
        TabView(selection: Binding(get: { router.phoneTab }, set: router.tapTab)) {
            Tab("Today", systemImage: "sun.max", value: Place.today) {
                NavigationStack(path: router.stack(.today)) {
                    PlaceSearch { _ in TodayBoardView() }.withPages()
                }
                .modifier(TabFrame(tab: .today))
            }
            Tab("Planner", systemImage: "calendar", value: Place.calendar) {
                NavigationStack(path: router.stack(.calendar)) {
                    CalendarPlace().withPages()
                }
                .modifier(TabFrame(tab: .calendar))
            }
            Tab(value: Place.ask) {
                NavigationStack(path: router.stack(.ask)) {
                    AskScreen().modifier(BarsFollowLook()).withPages()
                }
                .modifier(TabFrame(tab: .ask))
            } label: {
                Label { Text("Ask") } icon: { CraneMark.tabIcon(dark: colorScheme == .dark) }
            }
            Tab("Household", systemImage: "house", value: Place.home) {
                NavigationStack(path: router.stack(.home)) {
                    HomeScreen().withPages()
                }
                .modifier(TabFrame(tab: .home))
            }
            Tab("Apps", systemImage: AppShortcuts.symbol, value: Place.apps) {
                NavigationStack(path: router.stack(.apps)) {
                    PersonalApps().modifier(BarsFollowLook()).withPages()
                }
                .modifier(TabFrame(tab: .apps))
            }
        }
    }
}

/// The library uses the tablet's authorized destinations. Optional apps have no route until enabled.
struct PersonalApps: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.widthTier) private var tier
    @SwiftUI.AppStorage(AppShortcuts.preference) private var favorites = ""
    @State private var picker = false
    @State private var manage = false
    @State private var proposed: ShellItem<Place>?
    @State private var saving = false
    @State private var query = ""
    @State private var lists: [ListSummary] = []

    private var items: [ShellItem<Place>] {
        WideShell.destinations(store.deviceApps.active)
            .map(\.navigationItem).filter { $0.appKey != nil }
    }

    private var available: [ShellItem<Place>] {
        let choices = store.deviceApps.discoverable
        return Place.allCases.compactMap { place in
            guard let key = place.builtInApp, choices.contains(key) else { return nil }
            return place.navigationItem
        }
    }

    private var search: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        let ordered = AppLayout(items, favorites: favorites, capacity: items.count, expanded: true).shortcuts
        let visible = ordered.filter { $0.matches(search) }
        let more = available.filter { $0.matches(search) }
        let results = store.listsEnabled ? AppShortcuts.listLinks(lists, search: search) : []
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: Space.m) {
                    Color.clear.frame(height: 0).id("top")
                    if visible.isEmpty && more.isEmpty && results.isEmpty {
                        if search.isEmpty {
                            ContentUnavailableView("No apps enabled", systemImage: AppShortcuts.symbol,
                                                   description: Text("Apps enabled for this device will appear here."))
                        } else {
                            ContentUnavailableView.search(text: search)
                        }
                    }
                    if !visible.isEmpty { tiles(visible) }
                    if !results.isEmpty { listLinks(results) }
                    if !more.isEmpty { discover(more) }
                }
                .foregroundStyle(Palette.ink)
                .padding(.horizontal, Space.m).padding(.bottom, Space.m)
                .frame(maxWidth: 720)
                .frame(maxWidth: .infinity)
            }
            .background(Palette.paper.ignoresSafeArea())
            .scrollDismissesKeyboard(.interactively)
            .onChange(of: router.toTop[.apps]) {
                query = ""
                withAnimation(Motion.moving()) { proxy.scrollTo("top", anchor: .top) }
            }
        }
        .navigationTitle("Apps")
        .toolbar {
            if tier != .compact, items.count > 1 {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Shortcuts") { picker = true }
                        .popover(isPresented: $picker) {
                            AppPicker(items: items, selection: nil, editable: true, choose: { router.choose(.place($0)) }) {
                                picker = false
                            }
                        }
                }
            }
            if store.canManageHouseholdApps {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Manage apps", systemImage: "slider.horizontal.3") { manage = true }
                }
            }
        }
        .alert("Turn on \(proposed?.name ?? "this app")?",
               isPresented: Binding(get: { proposed != nil }, set: { if !$0 { proposed = nil } }),
               presenting: proposed) { item in
            Button("Turn On") { Task { await enable(item.id) } }
            Button("Cancel", role: .cancel) {}
        } message: { item in
            Text(item.setupMessage)
        }
        .sheet(isPresented: $manage) {
            if store.canManageHouseholdApps {
                NavigationStack {
                    HouseholdAppsPage()
                        .toolbar { ToolbarItem(placement: .confirmationAction) { Button("Done") { manage = false } } }
                }
            }
        }
        .toolbarBackground(Palette.paper, for: .navigationBar)
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: store.listsEnabled ? "Search apps and lists" : "Search apps")
        .task(id: "\(store.listsEnabled)|\(store.revision)") {
            guard store.listsEnabled else { lists = []; return }
            let loaded = try? await store.read { try await $0.familyLists() }
            if !Task.isCancelled { lists = loaded ?? [] }
        }
    }

    private func enable(_ app: Place) async {
        guard !saving, let key = available.first(where: { $0.id == app })?.app else { return }
        saving = true
        defer { saving = false }
        do {
            try await store.changeApp(key, enabled: true)
            query = ""
            Haptics.success()
        } catch {
            router.show((error as? CoreRefusal)?.words(for: .saving) ?? "Couldn’t turn on this app. Try again.")
        }
    }

    private func tiles(_ apps: [ShellItem<Place>]) -> some View {
        let minimum: CGFloat = typeSize > .xLarge ? 280 : 145
        let column = GridItem(apps.count == 1 ? .flexible() : .adaptive(minimum: minimum), spacing: Space.s)
        return LazyVGrid(columns: [column], spacing: Space.s) {
            ForEach(apps) { item in
                if let page = Router.appPage(item.id) {
                    let tile = VStack(alignment: .leading, spacing: Space.xxs) {
                        HStack {
                            appIcon(item)
                            Spacer()
                            Image(systemName: "chevron.right").font(.caption.bold()).foregroundStyle(Palette.ink2)
                        }.padding(.bottom, Space.xs)
                        Text(item.name).hfText(.item)
                        Text(item.libraryDetail).hfText(.small).foregroundStyle(Palette.ink2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .multilineTextAlignment(.leading)
                    .padding(Space.m)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(item.pickerColor.opacity(0.18))
                    .background(Palette.row)
                    .clipShape(RoundedRectangle(cornerRadius: 20))
                    .contentShape(Rectangle())
                    Group {
                        if tier == .compact {
                            NavigationLink(value: page) { tile }
                        } else {
                            // The tablet already has a column for each enabled app.
                            // Pushing onto Apps and moving the route mid-transition
                            // can leave an empty page when returning to the library.
                            Button {
                                router.stack(item.id).wrappedValue = []
                                router.choose(.place(item.id))
                            } label: { tile }
                        }
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(item.name)
                    .accessibilityHint(item.libraryDetail)
                    .accessibilityIdentifier("appLibrary.\(item.id.rawValue)")
                }
            }
        }
    }

    private func appIcon(_ app: ShellItem<Place>) -> some View {
        Image(systemName: app.symbol)
            .font(.system(size: 22, weight: .medium))
            .foregroundStyle(Palette.fixedInk)
            .frame(width: 44, height: 44)
            .background(app.pickerColor, in: RoundedRectangle(cornerRadius: 13))
            .accessibilityHidden(true)
    }

    private func listLinks(_ results: [ListSummary]) -> some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            Text(search.isEmpty ? "Active lists" : "Lists").hfText(.heading).accessibilityAddTraits(.isHeader)
            VStack(spacing: 0) {
                ForEach(results) { list in
                    if list.id != results.first?.id { Hairline() }
                    Button {
                        router.openApp(.lists, detail: [.list(ListRoute(id: list.id, name: list.name))])
                    } label: {
                        HStack(spacing: Space.s) {
                            ListIcon(icon: list.icon ?? (list.groceries ? "cart" : "list"))
                            Text(list.name).hfText(.item).multilineTextAlignment(.leading)
                            if list.isPrivateList { Image(systemName: "lock.fill").font(.caption) }
                            Spacer(minLength: 0)
                            Text("\(list.toGet)").hfText(.heading).monospacedDigit()
                                .padding(.horizontal, Space.xs).padding(.vertical, Space.xxs)
                                .background(Palette.paper, in: Capsule())
                            Image(systemName: "chevron.right").font(.caption.bold()).foregroundStyle(Palette.ink2)
                        }
                        .padding(.vertical, Space.s).contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(list.name)
                    .accessibilityValue(ListsWords.toGet(list.toGet) + (list.isPrivateList ? ", private" : ""))
                }
            }
            .padding(.horizontal, Space.m).background(Palette.row, in: RoundedRectangle(cornerRadius: 20))
        }
    }

    private func discover(_ apps: [ShellItem<Place>]) -> some View {
        VStack(alignment: .leading, spacing: Space.xs) {
            Text("Add to your household").hfText(.heading).accessibilityAddTraits(.isHeader)
            ForEach(apps) { item in
                Button { proposed = item } label: {
                    HStack(spacing: Space.s) {
                        appIcon(item)
                        VStack(alignment: .leading, spacing: Space.xxs) {
                            Text(item.name).hfText(.item)
                            Text(item.libraryDetail).hfText(.small).foregroundStyle(Palette.ink2)
                        }
                        Spacer(minLength: 0)
                        Image(systemName: "plus.circle").font(.title2)
                    }
                    .multilineTextAlignment(.leading)
                    .padding(Space.m)
                    .background(Palette.row, in: RoundedRectangle(cornerRadius: 18))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Set up \(item.name)")
                .disabled(saving)
                .accessibilityHint("Asks before turning this on for your household")
                .accessibilityIdentifier("appSetup.\(item.id.rawValue)")
            }
        }
    }
}

/// What the phone's tabs and the iPad's shell share: the sheets, the note at the foot, and what the app listens for.
private struct MainTabsShared: ViewModifier {
    /// From medium up an event or a to-do opens beside, not in a sheet.
    let opensBeside: Bool
    /// The window's tier (the shared pieces stand outside the tabs' own environment).
    var tier: WidthTier = .compact
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router

    private var meterScreen: String {
        let pages = switch router.place {
        case .today: router.todayPath.count
        case .lists: router.listsPath.count
        case .home: router.homePath.count
        case .ask: router.askPath.count
        default: router.morePaths[router.place]?.count ?? 0
        }
        return ForTesting.screenName(place: router.place, pagesIn: pages, sheet: router.sheet)
    }

    func body(content: Content) -> some View {
        @Bindable var router = router
        content
        // Keep speculative page draws away from launch and from people just moving between tabs.
        .task(id: router.place == .home) {
            guard router.place == .home else { return }
            await PageWarming.warm(store: store, router: router)
        }
        #if DEBUG
        // Debug builds: a lists or chores place seeds the Riveras' lists (and turns Lists on) before its tab is needed.
        .task(id: "\(store.phase)|\(router.place)|\(router.todayPath.count)") {
            await ListsLook.seedIfAsked(store)
            // A lists place opened before Lists was on: open it now its tab is there.
            if store.listsEnabled, let wanted = ListsLook.wantsPlace {
                ListsLook.wantsPlace = nil
                if router.phoneTab != .apps { router.place = wanted }
            }
        }
        #endif
        // The frame meter's line says which screen it's measuring.
        .onChange(of: meterScreen, initial: true) { _, name in FrameMeter.shared.screen = name }
        // An edit opened in the inspector must outlive the inspector when the window narrows.
        .sheet(item: $router.inspectorEdit) { review in
            NewEventSheet(day: review.item.startTime?.day, editing: review)
                .environment(store)
                .environment(router)
        }
        .sheet(item: Binding(get: {
            guard router.inspectorEdit == nil else { return nil }
            return router.sheet.flatMap { opensBeside && WideShell.opensBeside($0) ? nil : $0 }
        }, set: { (route: SheetRoute?) in
            if router.inspectorEdit == nil { router.sheet = route }
        })) { route in
            SheetContent(route: route)
                // A form or page scrolled under its title bar has a backing, not a smear; its foot scrolls clear of
                // whatever sits at the bottom.
                .scrollEdgeHardTop()
                .contentMargins(.bottom, FootFade.room, for: .scrollContent)
                .environment(store)
                .environment(router)
                .environment(\.photoLoader, store.photoLoader)
                .environment(\.photosVersion, store.photosVersion)
        }
        .sheet(item: Bindable(store).sameCalendarQuestion) { q in
            SameCalendarSheet(question: q)
        }
        // On the phone over the tabs; on an iPad each place's column hosts it (App/WideShell.swift), and this one only
        // over Settings, which stands over the whole window.
        .undoNote($router.note, shown: tier == .compact || router.place == .settings)
        // A phone joined: the quiet note while the app is in front; the notification opens Phones and iPads.
        // Kept until no sheet covers the foot, so it's seen.
        .onChange(of: store.joinedNotice) { _, text in
            guard let text, router.sheet == nil else { return }
            router.show(text)
            store.joinedNotice = nil
        }
        .onChange(of: router.sheet) { _, sheet in
            guard sheet == nil, let text = store.joinedNotice else { return }
            router.show(text)
            store.joinedNotice = nil
        }
        .onReceive(NotificationCenter.default.publisher(for: .openPhones)) { _ in
            SettingsPlaces.startAt = .phones
            router.present(.settings)
        }
        .onReceive(NotificationCenter.default.publisher(for: .openTodo)) { n in
            if let id = n.object as? String { router.present(.todo(id)) }
        }
        .onChange(of: store.deviceApps, initial: true) { _, apps in
            if store.household != nil { router.reconcileApps(apps.active) }
        }
        // Whatever came in a round, on any screen: a goal reached elsewhere is told.
        .onChange(of: store.revision) { Task { await RewardsTold.look(store) } }
        .onChange(of: store.lists) { old, new in
            guard store.hasHomeLists else { return }
            let removed = new.removedPages(since: old)
            PageReadAhead.remove(removed)
            router.removeMissingPages(removed)
        }
        .onChange(of: [store.status?.household, store.status?.device, store.status?.person]) { old, _ in
            guard old.contains(where: { $0 != nil }) else { return }
            PageReadAhead.clear()
            HomeNav.shared.clearAdditions()
            router.resetHousehold()
        }
        .onChange(of: store.hubReady) { _, ready in
            if !ready { router.dropHubLibrary() }
        }
        .onReceive(NotificationCenter.default.publisher(for: .openChores)) { _ in
            guard store.choresEnabled else { return }
            router.sheet = nil
            router.openApp(.chores(ChoresRoute(scrollToGoals: true)))
        }
    }
}

/// Each sheet route, to the screen that is it. The screens live in their own folders.
struct SheetContent: View {
    @Environment(HomeStore.self) private var store
    let route: SheetRoute

    var body: some View {
        switch route {
        case .settings: SettingsScreen()
        case .event(let id, let occurrence): EventSheet(event: id, occurrence: occurrence)
        case .newEvent(let day): NewEventSheet(day: day)
        case .todo(let id): TodoSheetScreen(todo: id)
        case .newTodo(let event): NewTodoSheet(beforeEvent: event)
        case .addToHome(.carOrBike): AddSheet(start: .vehicle)
        case .addToHome(.someoneWhoHelps): AddSheet(start: .helper)
        case .addToHome(.somethingAtHome): AddSheet(start: .appliance)
        case .addToHome(let what): AddToHomeSheet(adding: what)
        case .add(let start): AddSheet(start: start)
        case .catalog(let action, let subject): AddSheet(start: .search, action: action, subject: subject)
        case .airFilter: AirFilterSheet()
        case .calendars: CalendarsSheet()
        case .waitingForCopy: WaitingForCopySheet()
        case .invite: InviteSheet()
        case .sharedCSV(let url): SharedCSVSheet(url: url)
        case .sharedPhotos(let urls): SaveToPhotosSheet(urls: urls)
        case .askAbout(_, let name): AskAboutSheet(name: name)
        }
    }
}

extension View {
    /// The pages a tab's stack can push: someone's page, a day, all to-dos.
    func withPages() -> some View {
        navigationDestination(for: Pushed.self) { p in
            switch p {
            case .calendar: CalendarPlace()
            case .householdArea(let area): HouseholdAreaDestination(area: area).modifier(BarsFollowLook())
            case .entity(let e): EntityPageScreen(entity: e.id).modifier(BarsFollowLook())
            case .day(let d): DayScreen(day: d.day).modifier(BarsFollowLook())
            case .todos: TodosScreen().modifier(BarsFollowLook()).modifier(PushedOverBoard())
            case .chores(let r): ChoresScreen(scrollToGoals: r.scrollToGoals).modifier(BarsFollowLook()).modifier(PushedOverBoard())
            case .lists: ListsScreen().modifier(BarsFollowLook())
            case .list(let l): ListScreen(listID: l.id, name: l.name).modifier(BarsFollowLook())
            case .contacts: ContactsView().modifier(BarsFollowLook())
            case .contact(let c): ContactDetailView(contactID: c.id).modifier(BarsFollowLook())
            case .photos: PhotosView().modifier(BarsFollowLook())
            case .photoCollection(let c): PhotoCollectionView(collectionID: c.id).modifier(BarsFollowLook())
            case .hubLibrary: HubLibraryView().modifier(BarsFollowLook())
            }
        }
    }

    /// Today's and Home's toolbar: `+` (a menu of what it adds) and the household's picture, which opens Settings.
    /// On a child's device there's no `+`.
    func placeToolbar<Menu: View>(@ViewBuilder add: @escaping () -> Menu) -> some View {
        modifier(PlaceToolbar(add: add))
    }

    /// The same, with `+` doing one thing rather than opening a menu (Home's opens the adding sheet's search).
    func placeToolbar(addAction: @escaping () -> Void) -> some View {
        modifier(PlaceToolbar(add: { EmptyView() }, addAction: addAction))
    }
}

/// `+` and the household's picture, at the right of the toolbar.
struct PlaceToolbar<AddMenu: View>: ViewModifier {
    @ViewBuilder let add: () -> AddMenu
    /// When set, `+` is a button that does this, not a menu.
    var addAction: (() -> Void)?
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.placeTab) private var tab
    @Environment(\.placeSearch) private var search
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.widthTier) private var tier
    @State private var choosingAdd = false
    /// The night discs are the phone's over its painting; on a large screen the toolbar is always the system's
    /// (docs/app.md, The look): its own glass, a search field (PlaceSearchable) and `+`.
    private var overPainting: Bool { tier == .compact && (tab.map { PaintingBars.shared.over.contains($0) } ?? false) }

    func body(content: Content) -> some View {
        content.confirmationDialog("Add", isPresented: $choosingAdd, titleVisibility: .hidden) { add() }
        .toolbar {
            if #available(iOS 26, *) {
                if !store.cannotChange {
                    ToolbarItem(placement: .topBarTrailing) { addButton }
                        .sharedBackgroundVisibility(overPainting ? .hidden : .visible)
                }
                if let search, tier == .compact {
                    ToolbarItem(placement: .topBarTrailing) { searchButton(search) }
                        .sharedBackgroundVisibility(overPainting ? .hidden : .visible)
                }
                if tier == .compact {
                    ToolbarSpacer(.fixed, placement: .topBarTrailing)
                    ToolbarItem(placement: .topBarTrailing) { settingsButton }
                        .sharedBackgroundVisibility(overPainting ? .hidden : .visible)
                }
            } else {
                if !store.cannotChange {
                    ToolbarItem(placement: .topBarTrailing) { addButton }
                }
                if let search {
                    ToolbarItem(placement: .topBarTrailing) { searchButton(search) }
                }
                if tier == .compact {
                    ToolbarItem(placement: .topBarTrailing) { settingsButton }
                }
            }
        }
    }

    @ViewBuilder private var addButton: some View {
        let plus = ToolbarDisc(overPainting: overPainting) { Image(systemName: "plus") }.accessibilityLabel(tab == .home ? "Add to Household" : "Add")
        if let addAction {
            Button { addAction() } label: { plus }
        } else if typeSize.isAccessibilitySize {
            // At the largest sizes a menu runs off the foot of the screen: the iPhone's own list of
            // choices instead, which scrolls.
            Button { choosingAdd = true } label: { plus }
        } else {
            Menu { add() } label: { plus }
        }
    }

    private func searchButton(_ search: @escaping () -> Void) -> some View {
        Button { search() } label: { ToolbarDisc(overPainting: overPainting) { Image(systemName: "magnifyingglass") } }
            .accessibilityLabel("Search")
    }

    private var settingsButton: some View {
        Button {
            router.present(.settings)
        } label: {
            // In the same disc as + and search over a painting, with its cream ring.
            ToolbarDisc(overPainting: overPainting, disc: overPainting) { HouseholdPicture(size: 32, ringed: true) }
        }
        .accessibilityLabel("Settings")
    }
}

/// A toolbar control's 44 pt disc: over a painting, a night fill at 58% over a thin blur with a cream hairline and a
/// cream glyph, the same at every hour; on the system's bar, the system's own (the item's shared glass).
struct ToolbarDisc<Glyph: View>: View {
    let overPainting: Bool
    @Environment(\.colorScheme) private var colorScheme
    /// Its own night disc (over the painting); off where the system's shared glass is behind it.
    var disc: Bool?
    @ViewBuilder let glyph: () -> Glyph

    var body: some View {
        let own = disc ?? overPainting
        glyph()
            .font(.system(size: 17, weight: .semibold))
            .foregroundStyle(overPainting ? Palette.cream : Palette.ink)
            .frame(width: 44, height: 44)
            .background {
                if own {
                    // A night fill over a blur, not glass: the same at every hour and in either appearance (tinted
                    // glass took on the painting's colour underneath, cyan by day and orange at dusk).
                    Circle().fill(.ultraThinMaterial)
                    Circle().fill(Palette.night.opacity(0.58))
                    Circle().strokeBorder(Palette.cream.opacity(0.28), lineWidth: 0.5)
                }
            }
            .environment(\.colorScheme, own ? .dark : colorScheme)
    }
}

extension EnvironmentValues {
    /// Search from the toolbar's disc (Today and Home): what it does when tapped.
    @Entry var placeSearch: (() -> Void)? = nil
}

extension View {
    /// Search on a painting screen: a disc in the toolbar; tapped, the search field shows under the bar, and goes
    /// again when search is cancelled. Put it outside `.placeToolbar`.
    func placeSearchable(text: Binding<String>, presented: Binding<Bool>, prompt: String) -> some View {
        modifier(PlaceSearchable(text: text, presented: presented, prompt: prompt))
    }
}

/// The search field shown only while searching (so it never sits over the household's name at rest).
struct PlaceSearchable: ViewModifier {
    @Binding var text: String
    @Binding var presented: Bool
    let prompt: String
    @State private var shown = false
    @Environment(\.widthTier) private var tier

    func body(content: Content) -> some View {
        Group {
            if tier != .compact {
                // A large screen's toolbar is the system's: the search field for the place, always there at the
                // toolbar's trailing end (docs/app.md, The shell). The field is too narrow for the household's
                // prompt ("Search the Riveras' ho…"), so it says "Search", as a Mac's narrow field does.
                content.searchable(text: $text, isPresented: $presented, prompt: "Search")
            } else if shown {
                content.searchable(text: $text, isPresented: $presented, placement: .navigationBarDrawer(displayMode: .always), prompt: prompt)
            } else {
                content
            }
        }
        // A large screen's field is always there: no search button besides it.
        .environment(\.placeSearch, tier != .compact ? nil : { shown = true; presented = true })
        .onChange(of: presented) { _, now in if !now, text.isEmpty { shown = false } }
        .onChange(of: text) { _, t in if !t.isEmpty { shown = true } }
    }
}

/// "Is this the same calendar?" (section 4): this phone's calendar looks like one another phone already shares.
struct SameCalendarSheet: View {
    let question: SameCalendarQuestion
    @Environment(HomeStore.self) private var store

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Space.l) {
                Text("Is this the same calendar?").hfText(.title).foregroundStyle(Palette.ink)
                Text("\(question.name) is already here, from another device.").hfText(.body).foregroundStyle(Palette.ink2)
                VStack(spacing: Space.s) {
                    Button("The same calendar") { Task { await store.calendars.answerSameCalendar(question, same: true) } }
                        .buttonStyle(.main)
                    Button("A different one") { Task { await store.calendars.answerSameCalendar(question, same: false) } }
                        .borderedCapsule()
                }
            }
            .sideMargins()
            .padding(.top, Space.xl)
            .padding(.bottom, Space.l)
        }
        .scrollBounceBehavior(.basedOnSize)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .sheetBackground()
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
    }
}

/// "This iPhone was removed." with Back, above the tab bar, while a removed phone's household is looked through.
private struct ReadOnlyAccessory: ViewModifier {
    let back: (() -> Void)?
    let compact: Bool

    func body(content: Content) -> some View {
        if let back {
            if #available(iOS 26, *), compact {
                content.tabViewBottomAccessory { bar(back) }
            } else {
                content.safeAreaInset(edge: .bottom, spacing: 0) {
                    bar(back)
                        .padding(.vertical, Space.xs)
                        .background(.bar)
                }
            }
        } else {
            content
        }
    }

    private func bar(_ back: @escaping () -> Void) -> some View {
        HStack(spacing: Space.s) {
            Text("This \(UIDevice.current.model) was removed.").hfText(.body).foregroundStyle(Palette.ink2)
            Spacer(minLength: Space.xs)
            Button("Back", action: back).borderedCapsule()
        }
        .padding(.horizontal, Space.m)
    }
}

/// The title bar, and with it the status bar's clock, in the light or dark the screen is in now. Left to itself a
/// tab's bar keeps the look it had when the appearance changed while it was showing (Ask turned dark with a dark
/// clock on navy); naming the look outright redraws it. For Ask and pushed pages; a painting screen names its own
/// in `PaintingSoftening` (an outer one would win over its `.dark`).
struct BarsFollowLook: ViewModifier {
    @Environment(\.colorScheme) private var colorScheme

    func body(content: Content) -> some View {
        content.toolbarColorScheme(colorScheme, for: .navigationBar)
            .background { BarTitleFaces().frame(width: 0, height: 0).accessibilityHidden(true) }
    }
}

/// A page pushed over the iPad's Today board (All to-dos, Chores): an inline title, so no large title is drawn over
/// the list's first rows. The phone's are
/// untouched.
struct PushedOverBoard: ViewModifier {
    @Environment(\.widthTier) private var tier

    func body(content: Content) -> some View {
        if tier == .compact {
            content
        } else {
            // (Not an opaque bar: changing the bar's visibility on the push re-hosted the board's bar items without
            // their environment, and the app stopped.)
            content
                .navigationBarTitleDisplayMode(.inline)
        }
    }
}

/// What every tab's stack shares: which tab it is (for its toolbar's colours), a backing under the title bar when
/// a list or page scrolls under it, and room at every list's foot to scroll its last row clear of the tab bar.
struct TabFrame: ViewModifier {
    let tab: Place

    @Environment(\.dynamicTypeSize) private var typeSize

    func body(content: Content) -> some View {
        content
            .environment(\.placeTab, tab)
            // On an iPad, lines a readable width in the middle; the painting and the sheet still edge to edge.
            .readableColumn()
            // Only the toolbar needs a hard edge. Let the floating tab bar soften scrolling content
            // without a full-width cutoff at the top of the glass.
            .scrollEdgeHardTop()
            // At accessibility sizes the bar is taller and sits on text: its height and 24 pt more.
            .contentMargins(.bottom, typeSize.isAccessibilitySize ? 96 + FootFade.room : FootFade.room, for: .scrollContent)
    }
}

/// Search from a tab's toolbar (Today's; Home has its own in place): the iPhone's search button, opening the same
/// results as Home's in place of the screen while something is typed.
struct PlaceSearch<Screen: View>: View {
    @ViewBuilder let screen: (Bool) -> Screen
    @Environment(HomeStore.self) private var store
    @State private var query = ""
    @State private var presented = false

    private var searching: Bool { presented || !query.trimmingCharacters(in: .whitespaces).isEmpty }

    var body: some View {
        screen(searching)
            .overlay {
                if !query.trimmingCharacters(in: .whitespaces).isEmpty {
                    HomeSearchResults(query: query)
                        .listStyle(.insetGrouped)
                        .contentMargins(.top, Space.s, for: .scrollContent)
                }
            }
            .placeSearchable(text: $query, presented: $presented,
                             prompt: store.household?.name.map(HomeSearch.prompt) ?? "Search your home")
    }
}
