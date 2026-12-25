import Observation
import SwiftUI

// docs/app.md, "The places": the iPhone's native tabs, Settings behind the household's picture. A
// page about someone or something is pushed; everything else that's tapped opens as a sheet. These are the
// routes every screen uses to move between places, so no screen needs to know where another lives.

/// Stable route IDs. Calendar is the Planner tab and Home is the Household tab.
enum Place: String, Hashable, CaseIterable {
    case today, lists, home, ask, apps
    case calendar, chores, contacts, photos, settings

    var builtInApp: BuiltInApp? { BuiltInApp(rawValue: rawValue) }

    /// Apps has a real navigation stack on compact screens.
    static let phone: [Place] = [.today, .calendar, .ask, .home, .apps]
}

/// Every sheet the design names. Each opens over whatever is showing, with the drag indicator, and is swiped
/// down to close.
enum SheetRoute: Identifiable, Hashable {
    /// Settings, from the household's picture (section 20).
    case settings
    /// An event (section 10), or one occurrence of a repeating one.
    case event(RowID, occurrence: String?)
    /// New event (section 11), with the day already chosen from a day or Month.
    case newEvent(day: Day?)
    /// A to-do's sheet (section 12).
    case todo(RowID)
    /// New to-do (section 12), timed before an event when added from one.
    case newTodo(beforeEvent: RowID?)
    /// Adding to the home (section 16).
    case addToHome(HomeAddition)
    /// The one adding sheet (section 16): `+` opens it on the search; Who helps' add row on someone who helps.
    case add(AddStart)
    case catalog(AddAction, subject: RowID?)
    case airFilter
    /// The calendar sheet of setup's screen 4, offered again from Today.
    case calendars
    /// Waiting for a copy, or a phone held next to this one to refill it (Screens/Setup/CopyStateViews.swift).
    case waitingForCopy
    /// Inviting someone (sections 5 and 20).
    case invite
    /// A CSV file opened in or shared with Homefellow: the address book's import (App/Incoming.swift).
    case sharedCSV(URL)
    /// Photos shared with Homefellow: Save to Photos, a collection chosen.
    case sharedPhotos([URL])
    /// Ask about someone or something, from their page at wide on an iPad: the inspector beside the page (on a phone
    /// and at medium the page opens its own sheet). Its page and the name it's asked about by.
    case askAbout(RowID, name: String)

    var id: Self { self }
}

/// A page pushed onto a tab's stack: someone or something's page (section 15).
struct EntityRoute: Hashable {
    let id: RowID
}

/// A day pushed from the week strip, Week or Month (section 9).
struct DayRoute: Hashable {
    let day: Day
}

/// All to-dos, pushed from What needs you (section 12).
struct TodosRoute: Hashable {}

/// The chore chart, pushed from Today's row of the children's faces.
struct ChoresRoute: Hashable {
    var scrollToGoals = false
}

/// A list's page, pushed from Lists.
struct ListRoute: Hashable {
    let id: RowID
    /// Its name where the pusher knows it, so the page's large title is never pushed empty (an empty title that
    /// fills in later was left in the system's font).
    var name: String? = nil
}

/// The address book, pushed from Home.
struct ContactsRoute: Hashable {}

/// A household in the address book, pushed from it on an iPhone.
struct ContactRoute: Hashable {
    let id: RowID
}

/// Shared photo picks, pushed from Home.
struct PhotosRoute: Hashable {}

/// A photo collection, pushed from Photos on an iPhone.
struct PhotoCollectionRoute: Hashable {
    let id: RowID
}

/// The home library (the household's home hub's photos), pushed from Photos on an iPhone.
struct HubLibraryRoute: Hashable {}

/// One page on a tab's stack.
enum Pushed: Hashable {
    case householdArea(HouseholdArea)
    case calendar
    case entity(EntityRoute)
    case day(DayRoute)
    case todos(TodosRoute)
    case chores(ChoresRoute)
    case lists
    case list(ListRoute)
    case contacts(ContactsRoute)
    case contact(ContactRoute)
    case photos(PhotosRoute)
    case photoCollection(PhotoCollectionRoute)
    case hubLibrary(HubLibraryRoute)

    var app: BuiltInApp? {
        switch self {
        case .lists, .list: .lists
        case .chores: .chores
        case .contacts, .contact: .contacts
        case .photos, .photoCollection, .hubLibrary: .photos
        case .householdArea, .calendar, .entity, .day, .todos: nil
        }
    }

    /// Someone's or something's page.
    static func page(_ id: RowID) -> Pushed { .entity(EntityRoute(id: id)) }
}

/// A tab's pages, and opening one already there. Biscuit's page opens the groomer's, which opens Biscuit's: rather
/// than pushing Biscuit again (and again), opening a page already on the stack goes back to it, as Back would.
/// Checked in TabTapTests.swift.
enum PageStack {
    /// The stack after `new` was asked for, from `old`: one page pushed that's already there goes back to it;
    /// anything else (Back, the tab tapped again, a page not yet there) stands as asked.
    static func settled(old: [Pushed], new: [Pushed]) -> [Pushed] {
        guard new.count == old.count + 1, let last = new.last, Array(new.dropLast()) == old,
              let i = old.firstIndex(of: last) else { return new }
        return Array(old[...i])
    }

    /// A stack without the pages of something no longer there: it ends below the first one.
    static func without(_ id: RowID, in stack: [Pushed]) -> [Pushed] {
        guard let i = stack.firstIndex(of: .page(id)) else { return stack }
        return Array(stack[..<i])
    }
}

extension Array where Element == Pushed {
    mutating func append(_ r: EntityRoute) { push(.entity(r)) }
    mutating func append(_ r: DayRoute) { push(.day(r)) }
    mutating func append(_ r: TodosRoute) { push(.todos(r)) }

    /// Pushes a page, or goes back to it when it's already on the stack.
    mutating func push(_ p: Pushed) { self = PageStack.settled(old: self, new: self + [p]) }
}

/// Where the app is: the tab, each tab's pushed pages, the sheet showing, and the note at the foot.
@MainActor
@Observable
final class Router {
    // Tablet app content stays in its own native column. Apps resumes that column
    // until the user asks for the library, or the destination stops being available.
    var lastTabletApp: Place?
    private var availableApps: Set<BuiltInApp>?

    func permits(_ app: BuiltInApp?) -> Bool {
        guard let app, let availableApps else { return true }
        return availableApps.contains(app)
    }
    var place: Place = .today {
        didSet {
            if Self.appPage(place) != nil { lastTabletApp = place }
            #if DEBUG
            if place != oldValue { emitNav() }
            #endif
        }
    }
    var todayPath: [Pushed] = [] {
        didSet {
            #if DEBUG
            if todayPath != oldValue { emitNav() }
            #endif
        }
    }
    var listsPath: [Pushed] = [] {
        didSet {
            #if DEBUG
            if listsPath != oldValue { emitNav() }
            #endif
        }
    }
    var homePath: [Pushed] = [] {
        didSet {
            #if DEBUG
            if homePath != oldValue { emitNav() }
            #endif
        }
    }
    var askPath: [Pushed] = [] {
        didSet {
            #if DEBUG
            if askPath != oldValue { emitNav() }
            #endif
        }
    }
    /// These belong to the window. Neither is part of the household or restored on the next launch.
    let calendarPosition = CalendarPosition()
    var inspectorEdit: EventView?

    /// The phone Apps stack and the tablet’s additional stacks.
    var morePaths: [Place: [Pushed]] = [:] {
        didSet {
            #if DEBUG
            if morePaths != oldValue { emitNav() }
            #endif
        }
    }
    /// The selection in the tablet's Lists index. A nil selection shows its first list.
    var sidebarList: RowID?
    /// Moves on each time a tab is tapped while already showing: its screen scrolls back to its top.
    private(set) var toTop: [Place: Int] = [:]
    var sheet: SheetRoute? {
        didSet {
            #if DEBUG
            if sheet != oldValue {
                if let sheet {
                    DemoEvents.emit("sheet_open", detail: ["platform": "ios", "sheet": String(describing: sheet)])
                } else if let oldValue {
                    DemoEvents.emit("sheet_close", detail: ["platform": "ios", "sheet": String(describing: oldValue)])
                }
            }
            #endif
        }
    }
    /// The note at the foot with Undo ("Added to Thursday").
    var note: UndoNote?
    /// Debug builds only (a release build ignores it): a state to show in place of this phone's own, so a place can show setup, a removed
    /// phone or a restored one on a phone that's set up (`-HFPlace setup`).
    var lookAs: Phase?

    /// Opens a sheet.
    func present(_ route: SheetRoute) { sheet = route }

    /// What the iPad's inspector shows, shut by its own Close: it slides out as it slid in (shut without an animation it
    /// vanished in one frame, ipad-001).
    func closeBeside() { withAnimation(WideShell.reflow) { sheet = nil } }

    /// The compact bar must always have a valid selection, including the first frame of a resize.
    var phoneTab: Place {
        switch place {
        case .lists, .contacts, .photos, .chores: .apps
        case .settings: .today
        default: place
        }
    }

    /// Native roots in the Apps stack.
    static func appPage(_ place: Place) -> Pushed? {
        switch place {
        case .lists: .lists
        case .chores: .chores(ChoresRoute())
        case .contacts: .contacts(ContactsRoute())
        case .photos: .photos(PhotosRoute())
        default: nil
        }
    }

    /// Shared by app tiles and direct links. Replacing the path keeps an unrelated
    /// app out of Back history, and leaves the other four tabs alone.
    func openApp(_ root: Pushed, detail: [Pushed] = []) {
        guard permits(root.app), detail.allSatisfy({ permits($0.app) }) else { return }
        morePaths[.apps] = [root] + detail
        place = .apps
    }

    func openPlanner(todos: Bool = false) {
        morePaths[.calendar] = todos ? [.todos(TodosRoute())] : []
        place = .calendar
    }

    func enterCompactLayout() {
        if let id = sidebarList {
            if listsPath.isEmpty { listsPath = [.list(ListRoute(id: id))] }
            sidebarList = nil
        }
        if place == .settings {
            place = .today
            sheet = .settings
        }
        let origin = Place.phone.contains(place) ? lastTabletApp : place
        guard let origin else { return }
        lastTabletApp = nil
        if let root = Self.appPage(origin) {
            let pages = origin == .lists ? listsPath : morePaths.removeValue(forKey: origin) ?? []
            if origin == .lists { listsPath = [] }
            if place == origin { openApp(root, detail: pages) }
            else if morePaths[.apps, default: []].isEmpty { morePaths[.apps] = [root] + pages }
        }
    }

    func enterTabletLayout() {
        if let pages = morePaths[.apps], pages.first == .lists {
            listsPath = Array(pages.dropFirst())
            morePaths[.apps] = []
            lastTabletApp = .lists
            if place == .apps { place = .lists }
        }
        if case let .list(list) = listsPath.first {
            sidebarList = list.id
            listsPath.removeFirst()
        }
    }

    func chooseTabletApps() {
        if let app = lastTabletApp, permits(app.builtInApp), Self.appPage(place) == nil, place != .apps {
            place = app
        } else {
            lastTabletApp = nil
            tapTab(.apps)
        }
    }

    /// Keep each unaffected path, including pages beneath a retired link.
    /// Clear the app's own column as well as links pushed from other tabs.
    func reconcileApps(_ active: Set<BuiltInApp>) {
        availableApps = active
        if !permits(lastTabletApp?.builtInApp) { lastTabletApp = nil }
        if !permits(place.builtInApp) { place = .apps }
        if !active.contains(.lists) {
            sidebarList = nil
            listsPath = []
        }
        morePaths = morePaths.filter { permits($0.key.builtInApp) }
        trimPaths { !permits($0.app) }
    }

    private func trimPaths(where hidden: (Pushed) -> Bool) {
        func kept(_ stack: [Pushed]) -> [Pushed] {
            guard let i = stack.firstIndex(where: hidden) else { return stack }
            return Array(stack[..<i])
        }
        todayPath = kept(todayPath)
        listsPath = kept(listsPath)
        homePath = kept(homePath)
        askPath = kept(askPath)
        morePaths = morePaths.mapValues(kept)
    }

    /// A tab tapped. The tab already showing goes back to its start: its pages popped, its screen to the top.
    func tapTab(_ tab: Place) {
        guard permits(tab.builtInApp) else { return }
        guard TabTap.isReselect(current: place, tapped: tab) else { place = tab; return }
        switch tab {
        case .today: todayPath = []
        case .lists: listsPath = []
        case .home: homePath = []
        case .ask: askPath = []
        default: morePaths[tab] = []
        }
        toTop[tab, default: 0] += 1
    }

    /// Pushes someone's or something's page on the tab showing, or goes back to it when it's already there.
    func open(_ entity: RowID) {
        switch place {
        case .today: todayPath.push(.page(entity))
        case .lists: listsPath.push(.page(entity))
        case .home: homePath.push(.page(entity))
        case .ask: askPath.push(.page(entity))
        default: morePaths[place, default: []].push(.page(entity))
        }
    }

    /// Pushes a page on the tab showing, or goes back to it when it's already there.
    func push(_ page: Pushed) {
        guard permits(page.app) else { return }
        switch place {
        case .today: todayPath.push(page)
        case .lists: listsPath.push(page)
        case .home: homePath.push(page)
        case .ask: askPath.push(page)
        default: morePaths[place, default: []].push(page)
        }
    }

    /// Opens the address book in Apps, from wherever the app was (after a shared CSV file is imported, where what
    /// came in can be seen).
    func openAddressBook() {
        openApp(.contacts(ContactsRoute()))
    }

    /// The home library can be withdrawn separately from Photos.
    func dropHubLibrary() {
        trimPaths { $0 == .hubLibrary(HubLibraryRoute()) }
    }

    /// A tab's stack for its NavigationStack: a link pushing a page already there goes back to it.
    func stack(_ tab: Place) -> Binding<[Pushed]> {
        Binding(
            get: { [self] in
                switch tab {
                case .today: todayPath
                case .lists: listsPath
                case .home: homePath
                case .ask: askPath
                default: morePaths[tab] ?? []
                }
            },
            set: { [self] new in
                guard permits(tab.builtInApp), new.allSatisfy({ permits($0.app) }) else { return }
                switch tab {
                case .today: todayPath = PageStack.settled(old: todayPath, new: new)
                case .lists: listsPath = PageStack.settled(old: listsPath, new: new)
                case .home: homePath = PageStack.settled(old: homePath, new: new)
                case .ask: askPath = PageStack.settled(old: askPath, new: new)
                default: morePaths[tab] = PageStack.settled(old: morePaths[tab] ?? [], new: new)
                }
            })
    }

    func resetHousehold() {
        homePath = []
        removeEntityPages { _ in true }
        toTop[.home, default: 0] += 1
    }

    /// A refresh can remove an ancestor while a related page is still being read.
    /// Keep every other visited destination, including the area that opened the record.
    func removeMissingPages(_ ids: Set<RowID>) {
        guard !ids.isEmpty else { return }
        removeEntityPages(where: ids.contains)
    }

    private func removeEntityPages(where removed: (RowID) -> Bool) {
        func kept(_ stack: [Pushed]) -> [Pushed] {
            stack.filter { route in
                if case .entity(let page) = route { return !removed(page.id) }
                return true
            }
        }
        todayPath = kept(todayPath)
        listsPath = kept(listsPath)
        homePath = kept(homePath)
        askPath = kept(askPath)
        morePaths = morePaths.mapValues(kept)
    }

    /// Something deleted: no tab keeps its page, or the pages pushed from it.
    func dropPages(of entity: RowID) {
        todayPath = PageStack.without(entity, in: todayPath)
        listsPath = PageStack.without(entity, in: listsPath)
        homePath = PageStack.without(entity, in: homePath)
        askPath = PageStack.without(entity, in: askPath)
        morePaths = morePaths.mapValues { PageStack.without(entity, in: $0) }
    }

    /// Shows the note at the foot for eight seconds; `open` makes its words a link to where the change went.
    func show(_ text: String, undo: (@MainActor () async -> Void)? = nil, go: (label: String, run: @MainActor () -> Void)? = nil,
              open: (@MainActor () -> Void)? = nil) {
        note = UndoNote(text: text, undo: undo, go: go, open: open)
        #if DEBUG
        DemoEvents.emit("toast_shown", detail: ["platform": "ios", "text": text])
        #endif
    }

    #if DEBUG
    private func emitNav() {
        let currentStack: [Pushed]
        switch place {
        case .today: currentStack = todayPath
        case .lists: currentStack = listsPath
        case .home: currentStack = homePath
        case .ask: currentStack = askPath
        default: currentStack = morePaths[place] ?? []
        }
        var detail: [String: Any] = [
            "platform": "ios",
            "place": String(describing: place),
            "depth": currentStack.count,
        ]
        if let top = currentStack.last {
            detail["top"] = String(describing: top)
        }
        DemoEvents.emit("nav_change", detail: detail)
    }
    #endif
}

/// Telling a tab tapped again from a tab switched to. Checked in TabTapTests.swift.
enum TabTap {
    /// The tab tapped is the one already showing.
    static func isReselect(current: Place, tapped: Place) -> Bool { current == tapped }
}
