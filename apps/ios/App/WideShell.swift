import SwiftUI
import UIKit

// iPad navigation surrounds the same page stacks on both axes. Settings keeps its own split view,
// and the inspector stays attached to the current place.

enum WideShell {
    static func destinations(_ apps: Set<BuiltInApp>) -> [Place] {
        Place.phone + BuiltInApp.allCases.filter(apps.contains).map(\.place)
    }

    /// The routes that open in the inspector from medium up, rather than in a sheet: an event, a to-do, and a page's
    /// Ask (which its page routes here only at wide; docs/app.md, How things open).
    static func opensBeside(_ route: SheetRoute) -> Bool {
        switch route {
        case .event, .todo, .askAbout: true
        default: false
        }
    }

    /// The inspector's width.
    static let inspectorWidth: CGFloat = 340
    /// A column narrowing or widening beside an inspector, and what's in it moving with it: one settled movement
    /// in one motion, as long as the system's own inspector slide.
    static let reflow = Motion.settle(0.4)
    /// Upright, the column narrowing as the inspector slides over it: starting gently, so the inspector's edge leads.
    static let uprightOpening = Animation.easeInOut(duration: 0.38)

    /// How far the inspector lies over the content, given where the content ends and the inspector starts (in the
    /// window): none when it's shut or beside. Next to the sidebar the system slides the inspector over the content
    /// rather than narrowing it; the content is narrowed by this much instead, so it reflows beside the inspector.
    /// Checked in Tests/WidthTierTests.swift.
    static func inspectorOverlap(open: Bool, contentMaxX: CGFloat, inspectorMinX: CGFloat) -> CGFloat {
        guard open, inspectorMinX > 0 else { return 0 }
        return max(0, (contentMaxX - inspectorMinX).rounded())
    }

    /// UIKit keeps which columns a split view last had at its edges in the app's defaults and brings them back at the
    /// next launch. An inspector left open when the app was closed came back that way (kept as column 4 sideways, 999
    /// upright) as an empty column beside nothing open: the board stood in a narrow column with the rest of the window
    /// blank for good (ipad-008). Each launch forgets what was kept, so a place opens whole, its sidebar as the system
    /// sets it, and an inspector opens only when asked. Checked in Tests/WidthTierTests.swift.
    /// UIKit keeps the same in each window's saved scene too (Library/Saved Application State, a session's
    /// internalUserInfo.data), and that copy is the one read on the first launch after the iPad starts up: it is
    /// forgotten there as well, before the scene is brought back.
    static func forgetSplitColumns(_ defaults: UserDefaults = .standard, savedState: URL? = savedStateFolder) {
        for name in defaults.dictionaryRepresentation().keys where name.hasPrefix(splitKeys) {
            defaults.removeObject(forKey: name)
        }
        guard let savedState, let sessions = try? FileManager.default.contentsOfDirectory(at: savedState, includingPropertiesForKeys: nil) else { return }
        for session in sessions {
            let file = session.appendingPathComponent("internalUserInfo.data")
            guard let data = try? Data(contentsOf: file),
                  var kept = try? PropertyListSerialization.propertyList(from: data, format: nil) as? [String: Any],
                  kept.keys.contains(where: { $0.hasPrefix(splitKeys) }) else { continue }
            for name in kept.keys where name.hasPrefix(splitKeys) { kept[name] = nil }
            if let rest = try? PropertyListSerialization.data(fromPropertyList: kept, format: .binary, options: 0) {
                try? rest.write(to: file, options: .atomic)
            }
        }
    }

    private static let splitKeys = "com.apple.UIKit.UISplitViewController"

    /// Where UIKit saves the app's scenes between launches.
    static var savedStateFolder: URL? {
        guard let library = FileManager.default.urls(for: .libraryDirectory, in: .userDomainMask).first,
              let id = Bundle.main.bundleIdentifier else { return nil }
        return library.appendingPathComponent("Saved Application State/\(id).savedState")
    }

    /// Upright, the room an inspector takes from the content it lies over: all its width while it's open.
    static func uprightRoom(open: Bool) -> CGFloat { open ? inspectorWidth : 0 }

    /// The household app a pushed route stands for, when that app has its own place in the sidebar.
    static func ownPlace(_ p: Pushed, active: Set<BuiltInApp>) -> Place? {
        switch p {
        case .calendar: return .calendar
        case .chores, .contacts, .photos:
            guard let app = p.app, active.contains(app) else { return nil }
            return app.place
        default: return nil
        }
    }

    /// Give an app its own tablet column, keeping any detail pages already open in it.
    @MainActor
    static func liftHouseholdApps(router: Router, active: Set<BuiltInApp>) {
        // Transfer the visible stack last so a background tab cannot overwrite its detail.
        router.enterTabletLayout()
        let current = router.place
        let sources = [Place.today, .home, .apps]
        for from in sources.filter({ $0 != current }) + sources.filter({ $0 == current }) {
            let source = router.stack(from)
            let path = source.wrappedValue
            guard let i = path.firstIndex(where: { ownPlace($0, active: active) != nil }),
                  let to = ownPlace(path[i], active: active) else { continue }
            source.wrappedValue = Array(path[..<i])
            if from == current || to != current { router.morePaths[to] = Array(path.dropFirst(i + 1)) }
            if from == .apps { router.lastTabletApp = to }
            if current == from { router.place = to }
        }
    }

    /// Only the tablet shows a count, on the single Lists destination.
    static func listBadge(_ toGet: Int, tier: WidthTier) -> Int {
        tier == .compact ? 0 : toGet
    }
}

/// What the shell's tab bar or sidebar has selected: a place, or one of the lists under Lists.
enum ShellSpot: Hashable {
    case place(Place)
    case list(RowID)

    /// The spot for where the router is. Checked in Tests/WidthTierTests.swift.
    static func of(place: Place, sidebarList: RowID?) -> ShellSpot {
        if place == .lists, let sidebarList { return .list(sidebarList) }
        return .place(place)
    }
}

extension Router {
    /// A spot chosen in the tab bar or the sidebar: a place (its pages popped when it's chosen again), or one list.
    func choose(_ spot: ShellSpot) {
        switch spot {
        case .place(let p):
            if p == .apps { chooseTabletApps() }
            else if p == .lists, place == .lists, sidebarList != nil {
                sidebarList = nil
                listsPath = []
                place = .lists
            } else {
                tapTab(p)
            }
        case .list(let id):
            guard permits(.lists) else { return }
            if sidebarList != id { listsPath = [] }
            sidebarList = id
            place = .lists
        }
    }
}

extension BuiltInApp {
    var place: Place {
        switch self {
        case .lists: .lists
        case .chores: .chores
        case .contacts: .contacts
        case .photos: .photos
        }
    }
}

extension Place {
    var navigationItem: ShellItem<Place> {
        let words: (String, String) = switch self {
        case .today: ("Today", "sun.max")
        case .calendar: ("Planner", "calendar")
        case .home: ("Household", "house")
        case .ask: ("Ask", "text.bubble")
        case .lists: (BuiltInApp.lists.title, "list.bullet.rectangle")
        case .chores: (BuiltInApp.chores.title, "star")
        case .contacts: (BuiltInApp.contacts.title, "book.closed")
        case .photos: (BuiltInApp.photos.title, "photo")
        case .settings: ("Settings", "gearshape")
        case .apps: ("Apps", AppShortcuts.symbol)
        }
        return ShellItem(id: self, name: words.0, symbol: words.1, app: builtInApp)
    }
}

struct WideTabs: View {
    let tier: WidthTier
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @SwiftUI.AppStorage("tablet.expandedSidebar") private var wantsSidebar = false
    @State private var lists: [ListSummary] = []
    @State private var cameFrom: Place = .today

    // Compare values directly. Describing two navigation stacks allocates strings on every view update.
    private struct Promotion: Equatable {
        let today, home, apps: [Pushed]
        let destinations: [Place]
    }

    private var promotion: Promotion {
        Promotion(today: router.todayPath, home: router.homePath, apps: router.morePaths[.apps] ?? [], destinations: destinations)
    }

    private var destinations: [Place] {
        WideShell.destinations(store.deviceApps.active)
    }

    private var selected: Place {
        let current = router.place == .settings ? cameFrom : router.place
        return destinations.contains(current) ? current : .today
    }

    var body: some View {
        GeometryReader { geometry in
            let edge = NavigationEdge.of(geometry.size)
            let canExpand = NavigationEdge.allowsSidebar(geometry.size)
            HStack(spacing: 0) {
                if edge == .leading { navigation(edge, canExpand: canExpand) }
                VStack(spacing: 0) {
                    pages
                    if edge == .bottom { navigation(edge, canExpand: false) }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .background(Palette.paper.ignoresSafeArea())
            .accessibilityHidden(router.place == .settings)
            .overlay {
                if router.place == .settings {
                    WideSettings(back: { router.place = selected }).transition(.opacity)
                }
            }
            .animation(reduceMotion ? nil : .smooth(duration: 0.2), value: router.place == .settings)
        }
        .onChange(of: selected, initial: true) { _, now in cameFrom = now }
        .onChange(of: destinations, initial: true) { _, available in
            if let app = router.lastTabletApp, !available.contains(app) { router.lastTabletApp = nil }
            if router.place != .settings, !available.contains(router.place) { router.place = .apps }
        }
        .task(id: "\(store.revision)|\(store.listsEnabled)") { await loadLists() }
        .onChange(of: lists) { _, now in
            if let id = router.sidebarList, !now.contains(where: { $0.id == id }) { router.sidebarList = nil }
        }
        .onChange(of: promotion, initial: true) { _, _ in
            WideShell.liftHouseholdApps(router: router, active: store.deviceApps.active)
        }
        .background { WideShortcuts() }
    }

    private func navigation(_ edge: NavigationEdge, canExpand: Bool) -> some View {
        let expanded = canExpand && wantsSidebar
        let items = destinations.map { place in
            var item = place.navigationItem
            if place == .lists { item.count = WideShell.listBadge(lists.reduce(0) { $0 + $1.toGet }, tier: tier) }
            return item
        }
        return DeviceNavigation(edge: edge, items: items, selection: selected, expanded: expanded,
                                library: .apps, ask: .ask, choose: { place in
            router.choose(.place(place))
        }, head: {
            if expanded {
                SidebarHead().padding(.horizontal, 4)
            } else {
                Button { router.choose(.place(.settings)) } label: {
                    HouseholdPicture(size: 38).frame(width: 48, height: 48)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(store.household?.name ?? "Household")
                .accessibilityHint("Opens Settings")
            }
        }, foot: {
            if canExpand {
                Button {
                    withAnimation(reduceMotion ? nil : .smooth(duration: 0.22)) { wantsSidebar.toggle() }
                } label: {
                    Image(systemName: "sidebar.left").frame(maxWidth: .infinity, minHeight: 44)
                }
                .accessibilityLabel(expanded ? "Collapse sidebar" : "Expand sidebar")
                .keyboardShortcut("s", modifiers: [.control, .command])
                .foregroundStyle(Palette.ink2)
            }
            Button { router.choose(.place(.settings)) } label: {
                HStack {
                    Image(systemName: "gearshape")
                    if expanded { Text("Settings").font(.onest(16, .medium)) }
                }
                .frame(minWidth: 44, maxWidth: edge == .leading ? .infinity : 44, minHeight: 44)
            }
            .accessibilityLabel("Settings")
            .foregroundStyle(Palette.ink)
        })
    }

    /// TabView keeps the stacks alive. Its system bar is replaced by the one rail or dock above.
    private var pages: some View {
        TabView(selection: Binding(get: { selected }, set: { place in
            if place != selected, destinations.contains(place) { router.choose(.place(place)) }
        })) {
            ForEach(destinations, id: \.self) { p in
                place(p) { root(p) }
                    .background { TabletBarVisibility() }
                    .toolbar(.hidden, for: .tabBar)
                    .tag(p)
            }
        }
        .tabViewStyle(.tabBarOnly)
        .toolbarVisibility(.hidden, for: .tabBar)
    }

    @ViewBuilder private func root(_ p: Place) -> some View {
        switch p {
        case .today: PlaceSearch { _ in TodayBoardView() }
        case .calendar: CalendarPlace()
        case .home: HomeScreen()
        case .ask: AskScreen().modifier(BarsFollowLook())
        case .lists: ListsScreen().modifier(BarsFollowLook())
        case .chores: ChoresScreen(scrollToGoals: false).modifier(BarsFollowLook())
        case .contacts: ContactsView().modifier(BarsFollowLook())
        case .photos: PhotosView().modifier(BarsFollowLook())
        case .apps: PersonalApps().modifier(BarsFollowLook())
        case .settings: EmptyView()
        }
    }

    /// One place's column: its own stack of pages, and the inspector for an event or a to-do opened from it.
    private func place<Screen: View>(_ p: Place, @ViewBuilder screen: () -> Screen) -> some View {
        NavigationStack(path: router.stack(p)) {
            screen().withPages()
        }
        .modifier(WideFrame(tab: p))
    }

    private func loadLists() async {
        guard store.listsEnabled else { lists = []; return }
        if let l = try? await store.read({ try await $0.familyLists() }), !Task.isCancelled { lists = l }
    }
}

/// iPadOS can bring the system bar back above the navigation stack when rotating
/// upright. Keep the controller behind this tablet's rail and dock in sync with SwiftUI.
private struct TabletBarVisibility: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> Controller { Controller() }
    func updateUIViewController(_ controller: Controller, context: Context) {}

    final class Controller: UIViewController {
        override func viewDidLayoutSubviews() {
            super.viewDidLayoutSubviews()
            if let tabs = tabBarController, !tabs.isTabBarHidden {
                tabs.setTabBarHidden(true, animated: false)
            }
        }
    }
}

/// What every place's stack shares in the wide shell: which place it is, a backing under the title bar, and the
/// inspector. No readable column here: from medium up width becomes columns and panels, not margins. Where the
/// system lays the inspector over the content (beside the sidebar, or in portrait), the content is narrowed to end
/// where the inspector starts, so a board reflows beside it rather than running under it.
private struct WideFrame: ViewModifier {
    let tab: Place
    @Environment(Router.self) private var router
    @Environment(\.widthTier) private var tier
    @Environment(HomeStore.self) private var store
    /// Where the content ends and the inspector starts, in the window.
    @State private var contentMaxX: CGFloat = 0
    @State private var inspectorMinX: CGFloat = 0

    private var open: Bool { router.place == tab && router.sheet.map(WideShell.opensBeside) == true }
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// The narrowing as drawn: changed in its own animation (the measures it follows arrive with none).
    @State private var shownOverlap: CGFloat = 0
    /// What the inspector showed, kept while it slides out.
    @State private var closing: SheetRoute?
    /// The narrowing the column is going to (`shownOverlap` arrives there in its animation), and the column's width
    /// before any narrowing.
    @State private var targetOverlap: CGFloat = 0
    @State private var contentWidth: CGFloat = 0

    func body(content: Content) -> some View {
        let overlap = WideShell.inspectorOverlap(open: open, contentMaxX: contentMaxX, inspectorMinX: inspectorMinX)
        content
            .environment(\.placeTab, tab)
            .scrollEdgeHardTop()
            .contentMargins(.bottom, FootFade.room, for: .scrollContent)
            // Lists uses the final column width while the inspector moves. Today measures its available space directly.
            .environment(\.columnWidth, contentWidth > 0 ? max(0, contentWidth - targetOverlap) : nil)
            .padding(.trailing, shownOverlap)
            .onChange(of: overlap, initial: true) { _, now in
                // Upright the inspector always lies over the content: its room is taken as it opens (below), never
                // from measures that arrive as it slides.
                guard tier != .medium else { return }
                Task { @MainActor in
                    guard now != shownOverlap else { return }
                    targetOverlap = now
                    withAnimation(reduceMotion ? nil : WideShell.reflow) { shownOverlap = now }
                }
            }
            // Turned with an inspector open: the room for the new way up, at once.
            .onChange(of: tier) { _, now in
                targetOverlap = now == .medium ? WideShell.uprightRoom(open: open) : overlap
                shownOverlap = targetOverlap
            }
            .onChange(of: router.sheet, initial: true) { _, now in
                if let now, WideShell.opensBeside(now) { closing = now }
            }
            .onChange(of: open) { _, now in
                // Upright: the board takes its room in the same moment the inspector slides in, and gives it back as it
                // slides out, one settled movement each way (ipad-001).
                if tier == .medium {
                    targetOverlap = WideShell.uprightRoom(open: now)
                    // Opening, the column's edge starts after the inspector's, so it never runs ahead of it into an empty
                    // band; shutting, it follows the inspector out.
                    withAnimation(reduceMotion ? nil : now ? WideShell.uprightOpening : WideShell.reflow) { shownOverlap = targetOverlap }
                }
                // Sideways, the narrowing follows the measures (above); with nothing open there's none to follow, so it
                // goes back to none here too, never kept from an inspector opened earlier (ipad-nc-008).
                if tier != .medium, !now, shownOverlap != 0 || targetOverlap != 0 {
                    targetOverlap = 0
                    withAnimation(reduceMotion ? nil : WideShell.reflow) { shownOverlap = 0 }
                }
                // The inspector slides out showing what it showed, never an empty white panel; let go once it's out.
                guard !now else { return }
                Task { @MainActor in
                    try? await Task.sleep(for: .milliseconds(600))
                    if !open { closing = nil }
                }
            }
            // Shown again (another place chosen and this one back) with nothing open beside it: whole, at every width,
            // whatever an inspector left behind while it wasn't on screen (ipad-nc-008).
            .onAppear {
                if !open || tier == .medium {
                    targetOverlap = WideShell.uprightRoom(open: open)
                    shownOverlap = targetOverlap
                }
            }
            // Measured outside the narrowing, so narrowing never changes what's measured.
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { contentWidth = $0 }
            .onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).maxX } action: { contentMaxX = $0 }
            // The note at the foot, in this column while it's the place shown: beside the system's sidebar wherever
            // it is, and clear of an inspector lying over the column (Design/Components.swift).
            .undoNote(Bindable(router).note, shown: router.place == tab, trailing: overlap)
            .inspector(isPresented: Binding(
                get: { open },
                set: { if !$0, router.inspectorEdit == nil, router.sheet.map(WideShell.opensBeside) == true { router.sheet = nil } })) {
                Group {
                    if let route = router.sheet.flatMap({ WideShell.opensBeside($0) ? $0 : nil }) ?? closing {
                        SheetContent(route: route)
                            .id(route)
                            .environment(\.inInspector, true)
                    }
                }
                .frame(maxWidth: .infinity)
                // A hairline along its leading edge, so in dark it stays apart from the board beside it.
                .overlay(alignment: .leading) { Rectangle().fill(Palette.hairline).frame(width: 1).ignoresSafeArea() }
                .onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).minX } action: { inspectorMinX = $0 }
                .inspectorColumnWidth(WideShell.inspectorWidth)
            }
            // The painting reaches the status bar on either edge.
            .ignoresSafeArea(.container, edges: .top)
    }
}

extension EnvironmentValues {
    /// Shown in the iPad's inspector rather than a sheet: its Close shuts the inspector (App/WideShell.swift).
    @Entry var inInspector = false
    /// The width a place's column is narrowing or widening to beside an inspector, given at once while its edge moves
    /// (WideFrame); nil outside the iPad's shell.
    @Entry var columnWidth: CGFloat? = nil
}

/// The sidebar's head: the household's picture, its name and "Sam, on this iPad", the connection's line under it.
/// Tapped, Settings.
private struct SidebarHead: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router

    var body: some View {
        Button { router.choose(.place(.settings)) } label: {
            HStack(spacing: Space.s) {
                HouseholdPicture(size: 44)
                VStack(alignment: .leading, spacing: 2) {
                    Text(store.household?.name ?? "").hfText(.item).fontWeight(.semibold).foregroundStyle(Palette.ink).lineLimit(1)
                    Text("\(store.entity(store.me)?.name ?? "You"), on this \(UIDevice.current.model)").hfText(.small).foregroundStyle(Palette.ink2).lineLimit(1)
                    if let words = store.connection.words {
                        Text(store.connection == .notConnected ? "Not connected" : words).hfText(.small).foregroundStyle(Palette.ink2).lineLimit(1)
                    }
                }
                Spacer(minLength: 0)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .padding(.vertical, Space.xs)
        .accessibilityHint("Opens Settings")
    }
}

/// ⌘1–⌘9 for the places, ⌘, for Settings, ⌘N and ⇧⌘N for a new event and a new to-do.
private struct WideShortcuts: View {
    @Environment(HomeStore.self) private var store
    @Environment(Router.self) private var router

    var body: some View {
        let active = store.deviceApps.active
        let places = Place.phone.map { ($0, true) } + BuiltInApp.allCases.map { ($0.place, active.contains($0)) }
        ZStack {
            ForEach(Array(places.enumerated()), id: \.offset) { i, p in
                Button("") { router.choose(.place(p.0)) }
                    .keyboardShortcut(KeyEquivalent(Character("\(i + 1)")), modifiers: .command)
                    .disabled(!p.1)
            }
            Button("") { router.choose(.place(.ask)) }.keyboardShortcut("k", modifiers: .command)
            Button("") { router.choose(.place(.settings)) }.keyboardShortcut(",", modifiers: .command)
            if !store.cannotChange {
                Button("") { router.present(.newEvent(day: nil)) }.keyboardShortcut("n", modifiers: .command)
                Button("") { router.present(.newTodo(beforeEvent: nil)) }.keyboardShortcut("n", modifiers: [.command, .shift])
            }
        }
        .opacity(0)
        .accessibilityHidden(true)
    }
}
