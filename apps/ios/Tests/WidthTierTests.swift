import XCTest
@testable import Homefellow

/// The large-screen layout's decisions: which tier a width is, how the shell's selection follows
/// the router, the board's arrangement, the wide list page's line and Settings' sections.
@MainActor
final class WidthTierTests: XCTestCase {
    func testRetiredDestinationsAreTrimmedAcrossTabsAndCannotReopenFromAStaleLink() {
        let router = Router()
        let detail = Pushed.list(ListRoute(id: "groceries"))
        let home = Pushed.page("biscuit")
        router.homePath = [home, .lists, detail]
        router.todayPath = [.todos(TodosRoute()), .contacts(ContactsRoute()), home]
        router.askPath = [.photos(PhotosRoute())]
        router.morePaths[.apps] = [.lists, detail]
        router.morePaths[.contacts] = [home]
        router.morePaths[.calendar] = [home]
        router.choose(.list("groceries"))
        router.reconcileApps([.photos])
        XCTAssertEqual(router.place, .apps)
        XCTAssertNil(router.lastTabletApp)
        XCTAssertNil(router.sidebarList)
        XCTAssertEqual(router.homePath, [home])
        XCTAssertEqual(router.todayPath, [.todos(TodosRoute())])
        XCTAssertEqual(router.askPath, [.photos(PhotosRoute())])
        XCTAssertNil(router.morePaths[.contacts])
        XCTAssertEqual(router.morePaths[.calendar], [home])
        router.choose(.list("groceries"))
        router.openApp(.lists, detail: [detail])
        router.push(.contacts(ContactsRoute()))
        router.stack(.apps).wrappedValue = [.lists, detail]
        XCTAssertEqual(router.place, .apps)
        XCTAssertNil(router.sidebarList)
        XCTAssertTrue(router.stack(.apps).wrappedValue.isEmpty)
        router.reconcileApps([.lists, .photos])
        router.choose(.list("groceries"))
        XCTAssertEqual(router.sidebarList, "groceries")
        XCTAssertEqual(router.place, .lists)
        XCTAssertEqual(router.askPath, [.photos(PhotosRoute())])
    }

    func testDevicesChooseTheEdgeFromTheirActualWindow() {
        XCTAssertEqual(NavigationEdge.of(CGSize(width: 1194, height: 834)), .leading)
        XCTAssertEqual(NavigationEdge.of(CGSize(width: 834, height: 1194)), .bottom)
        XCTAssertEqual(NavigationEdge.of(CGSize(width: 720, height: 720)), .bottom)
        XCTAssertFalse(NavigationEdge.allowsSidebar(CGSize(width: 1099, height: 744)))
        XCTAssertTrue(NavigationEdge.allowsSidebar(CGSize(width: 1100, height: 744)))
        XCTAssertFalse(NavigationEdge.allowsSidebar(CGSize(width: 1150, height: 1200)))
    }

    func testShortcutsOnlyReorderVisibleAppsAndLeaveEveryRouteReachable() {
        let all = WideShell.destinations([.lists, .chores, .contacts, .photos]).map(\.navigationItem)
        let full = AppLayout(all, favorites: "", capacity: 15)
        XCTAssertEqual(full.shortcuts.map(\.id), [.lists, .chores])
        XCTAssertEqual(full.picker.map(\.id), [.lists, .chores, .contacts, .photos])
        XCTAssertTrue(full.inPicker(.photos))
        XCTAssertFalse(full.inPicker(.chores))
        let narrow = AppLayout(all, favorites: "photos,chores", capacity: 7)
        XCTAssertEqual(narrow.shortcuts.map(\.id), [.photos])
        let restricted = AppLayout(all.filter { $0.id != .photos }, favorites: "photos,chores,chores", capacity: 8)
        XCTAssertEqual(restricted.shortcuts.map(\.id), [.chores, .lists])
        XCTAssertFalse(restricted.inPicker(.photos))
        let tiny = AppLayout(all, favorites: "photos,lists", capacity: 3)
        XCTAssertEqual(tiny.primary.map(\.id), [.today, .calendar])
        XCTAssertTrue(tiny.inPicker(.ask))
        XCTAssertTrue(tiny.inPicker(.home))
        let smallest = AppLayout(all, favorites: "", capacity: 1)
        XCTAssertTrue(smallest.primary.isEmpty)
        XCTAssertEqual(smallest.picker.map(\.id), all.map(\.id))
        let expanded = AppLayout(all, favorites: "photos,lists", capacity: 3, expanded: true)
        XCTAssertEqual(expanded.shortcuts.map(\.id), [.photos, .lists, .chores, .contacts])
        XCTAssertFalse(expanded.inPicker(.contacts))
    }

    func testAppsHasItsOwnBackStackAndLeavesOtherTabsIntact() {
        let r = Router()
        r.todayPath = [.todos(TodosRoute())]
        r.homePath = [.page("biscuit")]
        r.tapTab(.apps)
        XCTAssertEqual(Router.appPage(.contacts), .contacts(ContactsRoute()))
        XCTAssertEqual(Router.appPage(.chores), .chores(ChoresRoute()))
        XCTAssertEqual(Router.appPage(.lists), .lists)
        r.push(.photos(PhotosRoute()))
        r.push(.photoCollection(PhotoCollectionRoute(id: "cards")))
        r.tapTab(.home)
        XCTAssertEqual(r.homePath, [.page("biscuit")])
        r.tapTab(.apps)
        XCTAssertEqual(r.stack(.apps).wrappedValue.count, 2)
        r.reconcileApps([.lists, .chores, .contacts])
        XCTAssertTrue(r.stack(.apps).wrappedValue.isEmpty)
        r.push(.chores(ChoresRoute()))
        r.tapTab(.apps)
        XCTAssertTrue(r.stack(.apps).wrappedValue.isEmpty)
        XCTAssertEqual(r.todayPath, [.todos(TodosRoute())])
    }

    func testBothEdgesOfferTheSameEnabledPlaces() {
        XCTAssertEqual(WideShell.destinations([.lists, .chores, .contacts, .photos]),
                       [.today, .calendar, .ask, .home, .apps, .lists, .chores, .contacts, .photos])
        XCTAssertEqual(WideShell.destinations([.contacts]),
                       [.today, .calendar, .ask, .home, .apps, .contacts])
    }

    func testCompactWindowKeepsTheCurrentHouseholdPageAndSheet() {
        let r = Router()
        let detail = Pushed.contact(ContactRoute(id: "miller"))
        r.place = .contacts
        r.morePaths[.contacts] = [detail]
        r.sheet = .newEvent(day: nil)
        XCTAssertEqual(r.phoneTab, .apps)
        r.enterCompactLayout()
        XCTAssertEqual(r.place, .apps)
        XCTAssertEqual(r.morePaths[.apps], [.contacts(ContactsRoute()), detail])
        XCTAssertEqual(r.sheet, .newEvent(day: nil))
        WideShell.liftHouseholdApps(router: r, active: [.contacts])
        XCTAssertEqual(r.place, .contacts)
        XCTAssertEqual(r.morePaths[.contacts], [detail])
        XCTAssertTrue(r.homePath.isEmpty)
    }

    func testListSelectionMovesBetweenIndexAndPhoneStack() {
        let r = Router()
        r.choose(.list("hardware"))
        r.choose(.place(.home))
        r.choose(.place(.lists))
        XCTAssertEqual(r.sidebarList, "hardware")
        r.enterCompactLayout()
        XCTAssertNil(r.sidebarList)
        XCTAssertEqual(r.morePaths[.apps], [.lists, .list(ListRoute(id: "hardware"))])
        r.enterTabletLayout()
        XCTAssertEqual(r.sidebarList, "hardware")
        XCTAssertTrue(r.listsPath.isEmpty)
    }

    func testAppsResumesAndReselectsAcrossWindows() {
        let r = Router()
        r.choose(.list("hardware"))
        r.choose(.place(.ask))
        r.choose(.place(.apps))
        XCTAssertEqual(r.place, .lists)
        r.choose(.place(.today))
        r.enterCompactLayout()
        XCTAssertEqual(r.place, .today)
        r.tapTab(.apps)
        XCTAssertEqual(r.morePaths[.apps], [.lists, .list(ListRoute(id: "hardware"))])
        r.enterTabletLayout()
        XCTAssertEqual(r.place, .lists)
        XCTAssertEqual(r.sidebarList, "hardware")
        r.choose(.place(.apps))
        XCTAssertEqual(r.place, .apps)
        XCTAssertNil(r.lastTabletApp)
    }

    func testNarrowingKeepsCalendarDayAndEvent() {
        let r = Router()
        r.place = .calendar
        let day = Day(year: 2026, month: 12, day: 12)
        r.calendarPosition.view = .month
        r.calendarPosition.monthChosen = day
        r.sheet = .event("dentist", occurrence: nil)
        r.enterCompactLayout()
        XCTAssertEqual(r.phoneTab, .calendar)
        XCTAssertEqual(r.calendarPosition.monthChosen, day)
        XCTAssertEqual(r.calendarPosition.view, .month)
        XCTAssertEqual(r.sheet, .event("dentist", occurrence: nil))
        XCTAssertTrue(r.todayPath.isEmpty)
        r.enterTabletLayout()
        WideShell.liftHouseholdApps(router: r, active: [])
        XCTAssertEqual(r.place, .calendar)
        XCTAssertTrue(r.todayPath.isEmpty)
    }

    func testCenterAskAndAppsRoundTrip() {
        XCTAssertEqual(Place.phone, [.today, .calendar, .ask, .home, .apps])
        XCTAssertEqual(KeyboardCommands.places.map(\.title), ["Today", "Planner", "Ask", "Household", "Apps"])
        let r = Router()
        let detail = Pushed.list(ListRoute(id: "groceries"))
        r.openApp(.lists, detail: [detail])
        r.openPlanner(todos: true)
        r.tapTab(.ask)
        r.tapTab(.apps)
        XCTAssertEqual(r.stack(.apps).wrappedValue, [.lists, detail])
        XCTAssertEqual(r.stack(.calendar).wrappedValue, [.todos(TodosRoute())])
        r.tapTab(.apps)
        XCTAssertTrue(r.stack(.apps).wrappedValue.isEmpty)
        r.openApp(.lists, detail: [detail])
        r.tapTab(.today)
        r.reconcileApps([.chores, .contacts, .photos])
        XCTAssertTrue(r.stack(.apps).wrappedValue.isEmpty)
        XCTAssertEqual(r.place, .today)
    }

    func testTiersByWidth() {
        XCTAssertEqual(WidthTier.of(width: 390), .compact)
        XCTAssertEqual(WidthTier.of(width: 599), .compact)
        XCTAssertEqual(WidthTier.of(width: 600), .medium)
        XCTAssertEqual(WidthTier.of(width: 834), .medium, "an 11-inch iPad in portrait")
        XCTAssertEqual(WidthTier.of(width: 1099), .medium)
        XCTAssertEqual(WidthTier.of(width: 1100), .wide)
        XCTAssertEqual(WidthTier.of(width: 1194), .wide, "an 11-inch iPad in landscape")
    }

    func testACompactSizeClassIsAlwaysThePhone() {
        XCTAssertEqual(WidthTier.of(sizeClass: .compact, width: 1194), .compact)
        XCTAssertEqual(WidthTier.of(sizeClass: nil, width: 834), .compact)
        XCTAssertEqual(WidthTier.of(sizeClass: .regular, width: 834), .medium)
        XCTAssertEqual(WidthTier.of(sizeClass: .regular, width: 1194), .wide)
        // Before the window's width is known, a regular width is at least medium.
        XCTAssertEqual(WidthTier.of(sizeClass: .regular, width: 0), .medium)
    }

    func testTheInspectorNarrowsWhatItLiesOver() {
        // Landscape beside the sidebar: the content runs to the window's edge, the inspector starts 340 pt in.
        XCTAssertEqual(WideShell.inspectorOverlap(open: true, contentMaxX: 1210, inspectorMinX: 870), 340)
        // Beside the content (the system narrowed it already): nothing more.
        XCTAssertEqual(WideShell.inspectorOverlap(open: true, contentMaxX: 870, inspectorMinX: 870), 0)
        // Shut, or not measured yet: the content keeps its width.
        XCTAssertEqual(WideShell.inspectorOverlap(open: false, contentMaxX: 1210, inspectorMinX: 870), 0)
        XCTAssertEqual(WideShell.inspectorOverlap(open: true, contentMaxX: 1210, inspectorMinX: 0), 0)
        XCTAssertTrue(BentoPlan([], width: 890 - 340 - 64, height: 720).stack)
        XCTAssertFalse(BentoPlan([], width: 1210 - 340 - 64, height: 720).stack)
        XCTAssertTrue(BentoPlan([], width: 834 - 340 - 48, height: 950).stack)
    }

    func testALaunchForgetsAnInspectorLeftOpen() throws {
        let suite = "WidthTierTests.inspector"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let key = "com.apple.UIKit.UISplitViewController.Root"
        // The app closed with an inspector open: UIKit kept it at the split view's trailing edge (4 sideways, 999
        // upright), and would bring it back empty.
        for kept in [4, 999] {
            defaults.set(["primaryEdgeSplitViewControllerColumn": 0, "secondaryEdgeSplitViewControllerColumn": kept], forKey: key)
            defaults.set("kept", forKey: "HFSomethingOfOurs")
            WideShell.forgetSplitColumns(defaults)
            XCTAssertNil(defaults.dictionary(forKey: key), "the inspector isn't brought back")
            XCTAssertEqual(defaults.string(forKey: "HFSomethingOfOurs"), "kept", "nothing else is forgotten")
        }
    }

    func testALaunchForgetsAnInspectorKeptInTheSavedScene() throws {
        // The first launch after the iPad starts up reads the window's saved scene, not the defaults (ipad-008).
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("WidthTierTests-\(UUID().uuidString)")
        let session = folder.appendingPathComponent("2C0BC23D")
        try FileManager.default.createDirectory(at: session, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        let file = session.appendingPathComponent("internalUserInfo.data")
        let kept: [String: Any] = ["com.apple.UIKit.UISplitViewController.Root": ["primaryEdgeSplitViewControllerColumn": 0, "secondaryEdgeSplitViewControllerColumn": 999],
                                   "SomethingElse": "kept"]
        try PropertyListSerialization.data(fromPropertyList: kept, format: .binary, options: 0).write(to: file)
        let defaults = try XCTUnwrap(UserDefaults(suiteName: "WidthTierTests.saved"))
        defer { defaults.removePersistentDomain(forName: "WidthTierTests.saved") }
        WideShell.forgetSplitColumns(defaults, savedState: folder)
        let left = try XCTUnwrap(PropertyListSerialization.propertyList(from: Data(contentsOf: file), format: nil) as? [String: Any])
        XCTAssertNil(left["com.apple.UIKit.UISplitViewController.Root"], "the inspector isn't brought back")
        XCTAssertEqual(left["SomethingElse"] as? String, "kept", "nothing else is forgotten")
    }

    func testListsCountOnlyInTheWideSidebar() {
        XCTAssertEqual(WideShell.listBadge(7, tier: .wide), 7)
        XCTAssertEqual(WideShell.listBadge(7, tier: .medium), 7, "the portrait dock shows the count too")
        XCTAssertEqual(WideShell.listBadge(7, tier: .compact), 0, "the phone's tab bar has no badges")
    }

    func testBoardColumns() {
        XCTAssertEqual(WidthTier.boardColumns(width: 390), 1)
        XCTAssertEqual(WidthTier.boardColumns(width: 834), 2)
        XCTAssertEqual(WidthTier.boardColumns(width: 1194), 3)
        XCTAssertTrue(BentoPlan([], width: 390, height: 640).stack)
        XCTAssertTrue(BentoPlan([], width: 844, height: 240).stack)
        XCTAssertEqual(TodayBoardLayout.margin(tier: .wide), 32)
        XCTAssertEqual(TodayBoardLayout.margin(tier: .medium), 24)
    }

    func testTheShellFollowsTheRouter() {
        XCTAssertEqual(ShellSpot.of(place: .today, sidebarList: nil), .place(.today))
        XCTAssertEqual(ShellSpot.of(place: .lists, sidebarList: nil), .place(.lists))
        XCTAssertEqual(ShellSpot.of(place: .lists, sidebarList: "groceries"), .list("groceries"))
        XCTAssertEqual(ShellSpot.of(place: .home, sidebarList: "groceries"), .place(.home), "a list is only chosen under Lists")

        let r = Router()
        r.choose(.list("groceries"))
        XCTAssertEqual(r.place, .lists)
        XCTAssertEqual(r.sidebarList, "groceries")
        r.listsPath.append(EntityRoute(id: "biscuit"))
        r.choose(.list("hardware"))
        XCTAssertEqual(r.listsPath, [], "another list starts at its own page")
        r.choose(.place(.lists))
        XCTAssertNil(r.sidebarList, "Lists itself: the lists beside the items")
        r.choose(.place(.calendar))
        XCTAssertEqual(r.place, .calendar)
        r.open("biscuit")
        XCTAssertEqual(r.stack(.calendar).wrappedValue, [.page("biscuit")], "the wide shell's places keep their own pages")
        r.choose(.place(.calendar))
        XCTAssertEqual(r.stack(.calendar).wrappedValue, [], "chosen again, back to its start")
        r.morePaths[.contacts] = [.page("biscuit")]
        r.dropPages(of: "biscuit")
        XCTAssertEqual(r.morePaths[.contacts], [])
    }

    func testAHouseholdAppOpenedInsideAPlaceIsChosenInTheSidebar() {
        let r = Router()
        r.place = .home
        r.homePath = [.contacts(ContactsRoute()), .contact(ContactRoute(id: "miller"))]
        WideShell.liftHouseholdApps(router: r, active: [.chores, .contacts, .photos])
        XCTAssertEqual(r.place, .contacts, "the address book is its own place")
        XCTAssertEqual(r.homePath, [], "Home keeps no Back to it")
        XCTAssertEqual(r.morePaths[.contacts], [.contact(ContactRoute(id: "miller"))], "what was opened in it comes along")

        r.place = .today
        r.todayPath = [.chores(ChoresRoute())]
        WideShell.liftHouseholdApps(router: r, active: [.chores, .contacts, .photos])
        XCTAssertEqual(r.place, .chores)
        XCTAssertEqual(r.todayPath, [])

        // Turned off, it has no place of its own: it stays pushed where it was opened.
        r.place = .home
        r.homePath = [.photos(PhotosRoute())]
        WideShell.liftHouseholdApps(router: r, active: [.chores, .contacts])
        XCTAssertEqual(r.place, .home)
        XCTAssertEqual(r.homePath, [.photos(PhotosRoute())])
        // All to-dos belongs to Today: never lifted.
        XCTAssertNil(WideShell.ownPlace(.todos(TodosRoute()), active: [.chores, .contacts, .photos]))
    }

    func testSettingsOwnColumn() {
        XCTAssertEqual(WideSettingsLayout.column, 320)
        XCTAssertEqual(WideSettingsLayout.pageMargin, Space.margin, "the page's title on its groups' edge")
        XCTAssertEqual(WideSettingsLayout.trailing(width: 890), 230, "groups from the title's edge, at most 640 across")
        XCTAssertEqual(WideSettingsLayout.trailing(width: 500), Space.margin, "narrower: the page's own margin")
    }

    func testOnlyAnEventOrAToDoOpensBeside() {
        XCTAssertTrue(WideShell.opensBeside(.event("e", occurrence: nil)))
        XCTAssertTrue(WideShell.opensBeside(.todo("t")))
        XCTAssertTrue(WideShell.opensBeside(.askAbout("b", name: "Biscuit")), "a page's Ask, beside the page at wide")
        XCTAssertFalse(WideShell.opensBeside(.newEvent(day: nil)), "a short task stays a sheet")
        XCTAssertFalse(WideShell.opensBeside(.settings))
        XCTAssertFalse(WideShell.opensBeside(.invite))
    }

    func testTheWideListsLine() {
        XCTAssertEqual(ListWide.subtitle(toGet: 7, ticked: 3), "7 to get · 3 ticked off")
        XCTAssertEqual(ListWide.subtitle(toGet: 0, ticked: 0), "Nothing to get")
        XCTAssertEqual(ListWide.subtitle(toGet: 2, ticked: 0), "2 to get")
    }

    func testSettingsSections() {
        let grownUp = SettingsSection.groups(childsDevice: false)
        XCTAssertEqual(grownUp.count, 5)
        XCTAssertEqual(grownUp.flatMap { $0 }.first, .household)
        XCTAssertTrue(grownUp.flatMap { $0 }.contains(.recovery))
        XCTAssertEqual(grownUp[2], [.people, .devices, .invite, .movingOut], "who's here, above inviting or moving out")
        let child = SettingsSection.groups(childsDevice: true).flatMap { $0 }
        XCTAssertFalse(child.contains(.recovery))
        XCTAssertFalse(child.contains(.invite))
        XCTAssertFalse(child.contains(.movingOut))
        XCTAssertTrue(child.contains(.people))
        XCTAssertEqual(SettingsSection(.phones), .devices)
        XCTAssertEqual(SettingsSection(.recovery), .recovery)
    }

}
