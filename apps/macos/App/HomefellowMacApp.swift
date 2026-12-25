import AppKit
import Combine
import SwiftUI

// Native macOS entry point for Homefellow: shared Rust core (`crates/ffi`) + shared Swift Core (`apps/ios/Core`),
// the Mac's shell (MacShellView), Settings window (Cmd+,), menu bar commands, and homefellow:// URL handling.

@main
struct HomefellowMacApp: App {
    @State private var store: HomeStore
    @State private var router = MacRouter()
    @State private var networkCancellable: AnyCancellable?
    /// Photos opened with Homefellow (Finder, or dropped on its Dock icon): Save to Photos.
    @State private var sharedPhotos: MacSharedPhotos?
    /// Photos that came while the household was still opening: shown once it's open.
    @State private var waitingPhotos: [URL] = []

    init() {
        // Scroll bars that show while scrolling, as on a trackpad, unless the person chose "Always" in System
        // Settings (their choice is in the global domain, over this one): no thick grey bar standing beside a board,
        // a sheet or a list of tiles when a mouse is plugged in.
        // (Set for this run only, in the arguments' domain, which is never written to disk.)
        if CFPreferencesCopyAppValue("AppleShowScrollBars" as CFString, kCFPreferencesAnyApplication) == nil {
            var arguments = UserDefaults.standard.volatileDomain(forName: UserDefaults.argumentDomain)
            arguments["AppleShowScrollBars"] = "WhenScrolling"
            UserDefaults.standard.setVolatileDomain(arguments, forName: UserDefaults.argumentDomain)
        }
        #if DEBUG
        // The preview household: `-HFPreview 1`, or `-HFDemoFamily YES` (the demo videos' name for it).
        if UserDefaults.standard.bool(forKey: "HFPreview") || UserDefaults.standard.bool(forKey: "HFDemoFamily") {
            // The preview home caught up a few minutes ago, as a Mac in use has (About's Last caught up), for this
            // run only: in the arguments' domain, never written to disk.
            var arguments = UserDefaults.standard.volatileDomain(forName: UserDefaults.argumentDomain)
            arguments["store.lastCaughtUp"] = Date.now.addingTimeInterval(-4 * 60)
            UserDefaults.standard.setVolatileDomain(arguments, forName: UserDefaults.argumentDomain)
            // The shared preview household, with what the real core would give that its double leaves out.
            let store = HomeStore(runner: MacPreviewSeed(PreviewRunner()), preview: true)
            Task { await store.refresh() }
            _store = State(initialValue: store)
            return
        }
        #endif
        _store = State(initialValue: HomeStore.open())
    }

    var body: some Scene {
        WindowGroup {
            MacRootView(store: store, router: router)
                .tint(MacPalette.controlOn)
                // The least is the window's own (its toolbar band included): the scene's is measured under the band.
                .frame(minWidth: MacWindowBounds.least.width, minHeight: MacWindowBounds.least.height - MacWindowBounds.band)
                .onAppear { startServices() }
                .onOpenURL { url in handleIncomingURL(url) }
                // A web invite link (https://homefellow.org/join#…) opened as a universal link.
                .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { activity in
                    if let url = activity.webpageURL { handleIncomingURL(url) }
                }
                // Back to the front: a round soon after, as the iPhone does when it becomes active.
                .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
                    guard MacFront.cameBack() else { return }
                    Task { await store.cameToFront() }
                }
                .sheet(item: $sharedPhotos) { photos in
                    MacSaveToPhotosSheet(store: store, router: router, urls: photos.urls)
                }
                // A link or a file opened with Homefellow goes to the window already open, not a new one.
                .handlesExternalEvents(preferring: ["*"], allowing: ["*"])
                .sheet(item: $router.sharedCSV) { file in
                    MacSharedCSVSheet(store: store, router: router, url: file.url)
                }
                .onChange(of: store.lists) { old, new in
                    if store.hasHomeLists { router.removeHomePages(new.removedPages(since: old)) }
                }
                .onChange(of: [store.status?.household, store.status?.device, store.status?.person]) { old, _ in
                    if old.contains(where: { $0 != nil }) { router.selectedEntityID = nil }
                    router.todayPerson = nil
                    router.todayReads = MacTodayReads()
                }
                .onChange(of: store.phase) { _, phase in
                    guard phase == .member else { return }
                    let photos = waitingPhotos
                    waitingPhotos = []
                    photos.forEach(handleIncomingURL)
                    guard let url = router.waitingCSV else { return }
                    router.waitingCSV = nil
                    handleIncomingURL(url)
                }
                .onReceive(NotificationCenter.default.publisher(for: .openChores)) { _ in
                    if store.choresEnabled { MacChoresNav.toGoals = true; router.section = .chores }
                }
                // A reminder clicked: Today, with the to-do's sheet open on it.
                .onReceive(NotificationCenter.default.publisher(for: .openTodo)) { note in
                    router.section = .today
                    router.todayAllTodos = false
                    if let id = note.object as? String, store.phase == .member { router.openTodo(id) }
                }
                // "Jo's iPhone joined the Riveras.", said once as the note at the foot while the app is in front.
                .onChange(of: store.joinedNotice) { _, notice in
                    guard let notice, store.phase == .member, !store.setupUnderway else { return }
                    router.showToast(notice)
                    store.joinedNotice = nil
                }
                .onChange(of: store.deviceApps, initial: true) { _, apps in
                    if store.household != nil { router.ensureValidSection(apps.active) }
                }
                .task(id: store.revision) {
                    await router.refreshWeather(for: store.household)
                    // A reward reached, wherever it was ticked: told after every change, on any screen.
                    if store.phase == .member { await RewardsTold.look(store) }
                }
        }
        // The compact toolbar: the window's three buttons stand in the middle of the shell's icon rail, and the
        // band that takes the clicks over a place's own header is as short as the system makes it.
        .windowToolbarStyle(.unifiedCompact)
        .defaultSize(MacWindowBounds.opens)
        .commands {
            MacUpdateCommands()
            // View's Show Sidebar and Hide Sidebar (⌃⌘S), as every Mac app's: the shell's sidebar and its icon rail.
            CommandGroup(before: .sidebar) {
                Button(router.sidebarShown ? "Hide Sidebar" : "Show Sidebar") { router.sidebarToggles += 1 }
                    .keyboardShortcut("s", modifiers: [.control, .command])
                    .disabled(!MacRootView.showsShell(phase: store.phase, underway: store.setupUnderway,
                                                      personNeeded: store.status?.personNeeded == true))
            }
            CommandGroup(replacing: .newItem) {
                Button("New Event…") {
                    guard store.phase == .member, !store.cannotChange else { return }
                    router.activeSheet = .newEvent(store.today)
                }
                .keyboardShortcut("e", modifiers: [.command, .shift])
                .disabled(store.phase != .member || store.cannotChange)

                Button("New To-Do…") {
                    guard store.phase == .member, !store.cannotChange else { return }
                    router.activeSheet = .newTodo(nil)
                }
                .keyboardShortcut("t", modifiers: [.command, .shift])
                .disabled(store.phase != .member || store.cannotChange)

                Divider()

                Button("Catch Up Now") {
                    store.syncSoon()
                }
                .keyboardShortcut("r", modifiers: .command)
                .disabled(store.phase != .member)
            }

            CommandMenu("Go") {
                Button("Today") { router.section = .today }
                    .keyboardShortcut("1", modifiers: .command)
                Button("Planner") { router.section = .calendar }
                    .keyboardShortcut("2", modifiers: .command)
                Button("Ask") { router.section = .ask }
                    .keyboardShortcut("3", modifiers: .command)
                Button("Household") { router.section = .home }
                    .keyboardShortcut("4", modifiers: .command)
                Button("Apps") {
                    router.selectApps(available: MacSection.visibleSections(store.deviceApps.active))
                }
                .keyboardShortcut("5", modifiers: .command)
                Divider()
                Button("All To-Dos") { router.section = .today; router.todayAllTodos = true }
                    .keyboardShortcut("t", modifiers: [.command, .option])

                if store.listsEnabled || store.choresEnabled || store.showsContacts || store.showsPhotos {
                    Divider()
                }
                if store.listsEnabled {
                    Button("Lists") { router.section = .lists }
                        .keyboardShortcut("6", modifiers: .command)
                }
                if store.choresEnabled {
                    Button("Chores") { router.section = .chores }
                        .keyboardShortcut("7", modifiers: .command)
                }
                if store.showsContacts {
                    Button("Address book") { router.section = .contacts }
                        .keyboardShortcut("8", modifiers: .command)
                }
                if store.showsPhotos {
                    Button("Photos") { router.section = .photos }
                        .keyboardShortcut("9", modifiers: .command)
                }
            }
        }

        // Note: SwiftUI's `.backgroundTask(.urlSession(_:))` is unavailable on macOS; `ModelDownloader`'s
        // background `URLSession` delivers completion events directly to `DownloadRelay` while the app runs.
        Settings {
            MacSettingsView(store: store, router: router)
                .id(store.accessGeneration)
                .tint(MacPalette.controlOn)
                .frame(minWidth: MacSettingsView.minWindowWidth, idealWidth: MacSettingsView.windowWidth, minHeight: 520, idealHeight: 600)
        }

    }

    private func startServices() {
        MacFront.started()
        store.showMergeUndo = { [router = $router] text, undo in
            router.wrappedValue.showToast(text, undoRun: undo)
        }
        store.accessDidChange = { [weak store, router = $router, photos = $sharedPhotos, waiting = $waitingPhotos] in
            guard let store else { return }
            router.wrappedValue = MacRouter()
            photos.wrappedValue = nil
            waiting.wrappedValue = []
            MacHomeNav.accessChanged()
            TodayModel.accessChanged()
            MacAsk.accessChanged()
            AskReadyKeeper.shared.accessChanged(store)
        }
        if networkCancellable == nil {
            networkCancellable = NetworkWatch.shared.cameBack.sink { [weak store] in
                store?.networkCameBack()
            }
        }
        Task {
            store.calendars.watch()
            #if DEBUG
            if let rectStr = UserDefaults.standard.string(forKey: "HFWindowRect") {
                let parts = rectStr.split(separator: ",").compactMap { Double($0.trimmingCharacters(in: .whitespaces)) }
                if parts.count == 4, let win = NSApplication.shared.windows.first(where: { $0.isVisible }), let scr = win.screen ?? NSScreen.main {
                    // Top-left screen points (x, y, w, h) -> AppKit bottom-left origin
                    let cocoaY = scr.frame.height - parts[1] - parts[3]
                    win.setFrame(NSRect(x: parts[0], y: cocoaY, width: parts[2], height: parts[3]), display: true)
                }
            }
            let defaults = UserDefaults.standard
            if defaults.bool(forKey: "HFResetHousehold") ||
                defaults.string(forKey: "HFJoinInvite") != nil ||
                defaults.string(forKey: "HFSeedMailbox") != nil {
                await store.refresh()
            }
            await DemoEvents.prepareDebugHousehold(store)
            #endif
            await store.cameToFront()
            // A Mac that joined before devices said their kind says it once: a computer.
            await store.sayDeviceTypeIfUnknown(PlatformDevice.coreDeviceType)
            AskReadyKeeper.shared.start(store)
            MacBackgroundReplan.start(store)
            await router.refreshWeather(for: store.household)
            #if DEBUG
            await openDebugPlace()
            if let dir = UserDefaults.standard.string(forKey: "HFMacSnapshotDir"), !dir.isEmpty {
                await captureDebugSnapshots(to: URL(fileURLWithPath: dir, isDirectory: true))
            }
            if let dir = UserDefaults.standard.string(forKey: "HFMacWindowShots"), !dir.isEmpty {
                await captureRealWindows(to: URL(fileURLWithPath: dir, isDirectory: true))
            }
            if let log = UserDefaults.standard.string(forKey: "HFMacStressLog"), !log.isEmpty {
                await stressPlaces(rounds: max(UserDefaults.standard.integer(forKey: "HFMacStress"), 1), log: URL(fileURLWithPath: log))
            }
            #endif
        }
    }

    #if DEBUG
    /// Debug builds only, for the demo videos: `-HFPlace <name>` opens a place once the household has been read:
    /// `today`, `calendar` (or `week`), `home`, `ask`, and `lists`, `chores`, `contacts` or `photos` when that
    /// household app is on. Any other name stays on Today. It waits for Today to say it's ready first: Today opens
    /// its inspector once its first reads land, which would otherwise come after the switch and show on the new place.
    private func openDebugPlace() async {
        guard let place = UserDefaults.standard.string(forKey: "HFPlace")?.lowercased(), !place.isEmpty else { return }
        for _ in 0..<40 where !router.placeReady { try? await Task.sleep(for: .milliseconds(100)) }
        switch place {
        case "today": router.section = .today
        case "apps": router.section = .apps
        case "planner", "calendar": router.section = .calendar
        case "week": router.calendarMode = .week; router.section = .calendar
        case "home": router.section = .home
        case "ask": router.section = .ask
        case "lists": if store.listsEnabled { router.section = .lists }
        case "chores": if store.choresEnabled { router.section = .chores }
        case "contacts": if store.showsContacts { router.section = .contacts }
        case "photos": if store.showsPhotos { router.section = .photos }
        default: break
        }
    }

    /// A stress walk, debug builds only (`tools/harness/mac.py stress`): with `-HFMacStressLog <file> -HFMacStress
    /// <rounds>` the app changes places quickly around an event or a to-do opened in a popover about 900 pt wide (and
    /// in the inspector, as the window crosses into Large), writes each step and the toolbar's items to the file as it
    /// goes, then `done` and quits. A run that stops short of `done` crashed.
    @MainActor
    private func stressPlaces(rounds: Int, log: URL) async {
        FileManager.default.createFile(atPath: log.path, contents: nil)
        let out = try? FileHandle(forWritingTo: log)
        func note(_ line: String) {
            out?.write(Data((line + "\n").utf8))
            try? out?.synchronize()
        }
        NSApplication.shared.activate()
        try? await Task.sleep(for: .milliseconds(1500))
        guard let window = NSApplication.shared.windows.first(where: { $0.isVisible }) else { note("no window"); return }
        let places = MacSection.visibleSections(store.deviceApps.active)
        // Mostly about 900 pt wide (the medium tier's edge), now and then across a tier.
        let widths: [CGFloat] = [900, 900, 900, 900, 905, 899, 960, 1280]
        var random = SystemRandomNumberGenerator()
        func pause(_ upTo: Int) async { try? await Task.sleep(for: .milliseconds(Int.random(in: 0...upTo, using: &random))) }
        // `-HFMacStressOpen 0` changes places with nothing open; `-HFMacStressClick 1` opens as from a click in the
        // place (else from the toolbar's edge); `-HFMacStressWidth 1000` starts at another width.
        let opens = UserDefaults.standard.object(forKey: "HFMacStressOpen") == nil || UserDefaults.standard.bool(forKey: "HFMacStressOpen")
        let clicks = UserDefaults.standard.bool(forKey: "HFMacStressClick")
        let start = CGFloat(UserDefaults.standard.object(forKey: "HFMacStressWidth") == nil ? 900 : UserDefaults.standard.integer(forKey: "HFMacStressWidth"))
        func bar() -> String { window.toolbar?.items.map(\.itemIdentifier.rawValue).joined(separator: " ") ?? "no toolbar" }
        window.setContentSize(CGSize(width: start, height: 700))
        for round in 1...rounds {
            router.section = .today
            await pause(250)
            router.lastClick = clicks ? MacClick(point: CGPoint(x: 300, y: 300), inContent: true, at: Date()) : nil
            let event = TodayModel.shared.agendaRows.lazy.compactMap { row -> AgendaItem? in
                if case .event(let item, _, _) = row.kind, !item.isBusyOnly { return item } else { return nil }
            }.first
            if opens, round % 3 != 0, let event {
                router.openEvent(event.event, occurrence: event.occurrence)
            } else if opens, let todo = store.todayTodos.first {
                router.inspectedStandIn = MacTodaySnapshots.standIn(todo, store: store)
                router.openTodo(todo.id)
            }
            await pause(400)
            note("\(round) opened at \(Int(window.frame.width)): popped \(router.popped != nil), inspected \(router.inspected != nil): \(bar())")
            if Int.random(in: 0..<4, using: &random) == 0 {
                let width = widths.randomElement(using: &random) ?? 900
                window.setContentSize(CGSize(width: width, height: 700))
                note("\(round) resized to \(Int(width))")
                await pause(150)
            }
            for _ in 0..<Int.random(in: 1...3, using: &random) {
                let place = places.randomElement(using: &random) ?? .calendar
                router.section = place
                note("\(round) to \(place.rawValue) from \(bar())")
                await pause(120)
            }
            if router.tier.inspects, Bool.random(using: &random) {
                router.inspect(router.inspected == nil ? .todo(store.todayTodos.first?.id ?? "t") : nil, animated: false)
                note("\(round) inspector toggled")
                await pause(120)
            }
            if window.frame.width > 1000 || Int.random(in: 0..<3, using: &random) == 0 {
                window.setContentSize(CGSize(width: start, height: 700))
            }
        }
        note("done")
        NSApplication.shared.terminate(nil)
    }

    /// Walk-throughs, debug builds only: with `-HFMacSnapshotDir <folder>` the app writes a PNG of each place in the
    /// sidebar and quits. With `-HFMacSnapshotExtras 1` it also writes the screens the sidebar doesn't reach, each
    /// drawn in a window of its own: the Settings tabs, the ways in before there's a household, and the sheets.
    @MainActor
    private func captureDebugSnapshots(to dir: URL) async {
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        if let look = UserDefaults.standard.string(forKey: "HFAppearance")?.lowercased() {
            NSApplication.shared.appearance = NSAppearance(named: look == "light" ? .aqua : .darkAqua)
        }
        try? await Task.sleep(for: .milliseconds(900))
        let sections: [MacSection] = MacSection.visibleSections(store.deviceApps.active)
        // Each place at the walk-through's sizes (`MacSnapshotSizes`). The whole window is drawn, toolbar and all.
        let sizes = MacSnapshotSizes.all
        for (suffix, size) in sizes {
            guard let window = NSApplication.shared.windows.first(where: { $0.isVisible }) else { break }
            // In front and key, as a window someone is using draws (a window behind greys its controls).
            NSRunningApplication.current.activate(options: [.activateAllWindows])
            NSApplication.shared.activate()
            window.makeKeyAndOrderFront(nil)
            window.orderFrontRegardless()
            window.setContentSize(size)
            for sec in sections {
                router.section = sec
                try? await Task.sleep(for: .milliseconds(suffix.isEmpty ? 1000 : 700))
                Self.writeWindow(window, to: dir.appendingPathComponent("\(sec.rawValue)\(suffix).png"))
                // All to-dos, which opens in Today's place, then back to the board.
                if sec == .today {
                    router.todayAllTodos = true
                    try? await Task.sleep(for: .milliseconds(900))
                    Self.writeWindow(window, to: dir.appendingPathComponent("todos\(suffix).png"))
                    router.todayAllTodos = false
                    try? await Task.sleep(for: .milliseconds(500))
                }
                // New list, in its popover from the + that opens it (the index's, or the narrow header's), then shut.
                if sec == .lists {
                    router.addingList = true
                    try? await Task.sleep(for: .milliseconds(1100))
                    Self.writeWithPopovers(window, to: dir.appendingPathComponent("lists-new-list\(suffix).png"))
                    router.addingList = false
                    try? await Task.sleep(for: .milliseconds(600))
                }
                // The Calendar's day and month in the window too, under their titles in the toolbar.
                if sec == .calendar {
                    let was = router.calendarMode
                    for mode in [MacCalendarMode.day, .month] {
                        router.calendarMode = mode
                        try? await Task.sleep(for: .milliseconds(900))
                        Self.writeWindow(window, to: dir.appendingPathComponent("calendar-in-\(mode.rawValue.lowercased())\(suffix).png"))
                    }
                    router.calendarMode = was
                }
                // Home with a page open in the content (its actions in the toolbar), then back to the board.
                if sec == .home, let first = store.lists.people.first?.id {
                    router.selectedEntityID = first
                    try? await Task.sleep(for: .milliseconds(1200))
                    Self.writeWindow(window, to: dir.appendingPathComponent("home-page\(suffix).png"))
                    if let pet = store.lists.animals.first?.id {
                        router.selectedEntityID = pet
                        try? await Task.sleep(for: .milliseconds(1200))
                        Self.writeWindow(window, to: dir.appendingPathComponent("home-page-animal\(suffix).png"))
                        // Ask about Biscuit, beside the page in the inspector at Large.
                        if MacWidthTier.of(size.width).inspects {
                            router.inspect(.ask("Biscuit"), animated: false)
                            try? await Task.sleep(for: .milliseconds(1500))
                            Self.writeWindow(window, to: dir.appendingPathComponent("home-page-ask\(suffix).png"))
                            router.inspect(nil, animated: false)
                        }
                    }
                    router.selectedEntityID = nil
                }
                // Today with an event open in the inspector, then a to-do (a large window: below it they open
                // in a popover, the board left whole).
                if sec == .today, MacWidthTier.of(size.width).inspects {
                    if let ev = TodayModel.shared.agendaRows.lazy.compactMap({ row -> AgendaItem? in
                        if case .event(let item, _, _) = row.kind, !item.isBusyOnly { return item } else { return nil }
                    }).first {
                        router.openEvent(ev.event, occurrence: ev.occurrence)
                        try? await Task.sleep(for: .milliseconds(1200))
                        Self.writeWindow(window, to: dir.appendingPathComponent("today-inspector-event\(suffix).png"))
                    }
                    if let todo = store.todayTodos.first {
                        router.inspectedStandIn = MacTodaySnapshots.standIn(todo, store: store)
                        router.openTodo(todo.id)
                        try? await Task.sleep(for: .milliseconds(1200))
                        Self.writeWindow(window, to: dir.appendingPathComponent("today-inspector-todo\(suffix).png"))
                    }
                    router.inspect(nil, animated: false)
                    router.activeSheet = nil
                }
                // Below it, the same event and to-do in a popover, each opened by a real click on its row on the
                // board (as a person opens it), so the popover hangs from that row: the first of today's events
                // in This week, then the first row of What needs you.
                if sec == .today, !MacWidthTier.of(size.width).inspects {
                    router.lastClick = nil
                    if let ev = TodayModel.shared.agendaRows.lazy.compactMap({ row -> AgendaItem? in
                        if case .event(let item, _, _) = row.kind, !item.isBusyOnly { return item } else { return nil }
                    }).first, let frame = MacSnapshotTargets.inWindow("event:\(ev.event):\(ev.occurrence ?? "")", window) {
                        Self.click(window, at: CGPoint(x: frame.midX, y: frame.midY))
                        try? await Task.sleep(for: .milliseconds(1400))
                        Self.writeWithPopovers(window, to: dir.appendingPathComponent("today-popover-event\(suffix).png"))
                        router.popped = nil
                        try? await Task.sleep(for: .milliseconds(500))
                    }
                    // Where the clicks land, noted beside the pictures (frames as noted, the place's, the window's).
                    let log = MacSnapshotTargets.frames.filter { $0.key.hasPrefix("todo:needs") || $0.key.hasPrefix("event:") || $0.key == "detail" }
                        .map { "\($0.key) \($0.value)" }.sorted().joined(separator: "\n")
                    try? Data("window \(window.frame)\n\(log)\n".utf8).write(to: URL(fileURLWithPath: "/tmp/hf-mac-clicks\(suffix).txt"))
                    if let todo = store.todayTodos.first, let frame = MacSnapshotTargets.inWindow("todo:needs:\(todo.id)", window) {
                        router.inspectedStandIn = MacTodaySnapshots.standIn(todo, store: store)
                        Self.click(window, at: CGPoint(x: frame.minX + min(120, frame.width / 2), y: frame.midY))
                        try? await Task.sleep(for: .milliseconds(1400))
                        Self.writeWithPopovers(window, to: dir.appendingPathComponent("today-popover-todo\(suffix).png"))
                        router.popped = nil
                        try? await Task.sleep(for: .milliseconds(500))
                    }
                    for (name, point) in Self.snapshotClicks(suffix) {
                        Self.click(window, at: point)
                        try? await Task.sleep(for: .milliseconds(1400))
                        Self.writeWithPopovers(window, to: dir.appendingPathComponent("\(name)\(suffix).png"))
                        router.popped = nil
                        try? await Task.sleep(for: .milliseconds(500))
                    }
                    router.inspectedStandIn = nil
                }
            }
        }
        if let window = NSApplication.shared.windows.first(where: { $0.isVisible }) {
            window.setContentSize(MacWindowBounds.opens)
            try? await Task.sleep(for: .milliseconds(500))
        }
        if UserDefaults.standard.bool(forKey: "HFMacSnapshotExtras") {
            await captureExtraSnapshots(to: dir)
        }
        try? Data("done".utf8).write(to: dir.appendingPathComponent("done.txt"))
        NSApplication.shared.terminate(nil)
    }

    /// With `-HFMacWindowShots <folder>`: the app's own windows as they open, with no stand-ins: the main window
    /// (setup, before there's a household), then the Settings window opened as ⌘, opens it, each in front. Each is
    /// written as `window-<title>.png` with its size in `windows.txt`; the app stays open.
    @MainActor
    private func captureRealWindows(to dir: URL) async {
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        if let look = UserDefaults.standard.string(forKey: "HFAppearance")?.lowercased() {
            NSApplication.shared.appearance = NSAppearance(named: look == "light" ? .aqua : .darkAqua)
        }
        NSApplication.shared.activate()
        try? await Task.sleep(for: .milliseconds(2500))
        var sizes = ""
        func write(_ window: NSWindow, _ name: String) {
            Self.writeWindow(window, to: dir.appendingPathComponent("window-\(name).png"))
            let titlebar = window.frame.height - window.contentLayoutRect.height
            sizes += "\(name) \(window.identifier?.rawValue ?? ""): \(Int(window.frame.width)) × \(Int(window.frame.height)), key \(window.isKeyWindow), "
                + "titled \(window.styleMask.contains(.titled)), titlebar \(Int(titlebar)) pt, movable \(window.isMovable), toolbar \(window.toolbar != nil)\n"
            // What a click at the top edge lands on (over the painting, then the middle), and whether it drags the window.
            if let frame = window.contentView?.superview {
                for x in [180, frame.bounds.width / 2] {
                    let hit = frame.hitTest(CGPoint(x: x, y: frame.bounds.height - 12))
                    sizes += "  top at x \(Int(x)): \(hit.map { String(describing: type(of: $0)) } ?? "nothing"), drags \(hit?.mouseDownCanMoveWindow ?? false)\n"
                }
            }
        }
        if let main = NSApplication.shared.windows.first(where: { $0.isVisible }) {
            write(main, "main")
            // And at its smallest, then back.
            let was = main.frame
            main.setContentSize(main.contentMinSize)
            try? await Task.sleep(for: .milliseconds(800))
            write(main, "main-smallest")
            main.setFrame(was, display: true)
        }
        if store.phase == .member {
            // The app menu's Settings… item, as ⌘, chooses it.
            if let menu = NSApplication.shared.mainMenu?.items.first?.submenu,
               let item = menu.items.firstIndex(where: { $0.keyEquivalent == "," }) {
                menu.performActionForItem(at: item)
            }
            try? await Task.sleep(for: .milliseconds(2000))
            if let settings = NSApplication.shared.windows.first(where: { $0.isVisible && $0.identifier?.rawValue.contains("Settings") == true })
                ?? NSApplication.shared.keyWindow {
                write(settings, "settings")
                // The same window behind the main one, as an inactive window draws it.
                NSApplication.shared.windows.first(where: { $0.isVisible && $0 !== settings })?.makeKeyAndOrderFront(nil)
                try? await Task.sleep(for: .milliseconds(800))
                write(settings, "settings-behind")
            }
        }
        try? Data(sizes.utf8).write(to: dir.appendingPathComponent("windows.txt"))
    }

    /// The Settings tabs, the ways in, and every sheet that can be shown from what the preview home holds.
    @MainActor
    private func captureExtraSnapshots(to dir: URL) async {
        // Ask's chat, chats, readiness lines and Ask about Biscuit (first: quick to look at on their own)
        await MacAskSnapshots.capture(store: store, router: router) { name, size, view in
            await snapshot(name, to: dir, size: size) { view }
        }
        // Talking with Ask: the stage in each phase, the ready pill, what went wrong
        await MacVoiceSnapshots.capture(store: store, router: router) { name, size, view in
            await snapshot(name, to: dir, size: size) { view }
        }
        // The places' empty states (the preview home is a full one)
        await MacEmptySnapshots.capture(store: store, router: router) { name, size, view in
            await snapshot(name, to: dir, size: size) { view }
        }
        await captureSettingsWindow(to: dir)

        // Setup's window, every step of it, and the removed, restored and can't-open screens.
        await MacSetupSnapshots.capture(store: store) { name, size, view in
            await snapshot(name, to: dir, size: size) { view }
        }

        // Today's and the Calendar's sheets and views
        await MacTodaySnapshots.capture(store: store, router: router) { name, size, view in
            await snapshot(name, to: dir, size: size) { view }
        }

        // Home's sheets
        await MacHomeSnapshots.capture(store: store, router: router) { name, view in
            await snapshot(name, to: dir) { view }
        }

        // The household apps' sheets
        await MacListsSnapshots.capture(store: store, router: router) { name, size, view in
            await snapshot(name, to: dir, size: size) { view }
        }
        let contacts = (try? await store.read { try await $0.contacts() }) ?? []
        await snapshot("sheet-contact", to: dir) {
            MacContactEditorSheet(store: store, editing: contacts.first, knownTags: ContactsWords.allTags(contacts)) { _ in }
        }
        await snapshot("sheet-contacts-export", to: dir) {
            MacContactsExportSheet(store: store, tags: ContactsWords.allTags(contacts), years: ContactsWords.years(around: store.today)) { _ in }
        }
        await snapshot("sheet-contacts-import", to: dir) {
            MacContactsImportSheet(store: store, file: MacContactsFile(csv: "Name,Street,City,State,ZIP\nThe Miller Family,12 Oak St,Springfield,IL,62704\nAunt Sarah,4 Elm Rd,Dayton,OH,45402\n", name: "cards.csv"), year: String(store.today.year)) { _ in }
        }
        await snapshot("sheet-save-to-photos", to: dir) {
            MacSaveToPhotosSheet(store: store, router: router, urls: [URL(fileURLWithPath: "/tmp/lake-1.jpg"), URL(fileURLWithPath: "/tmp/lake-2.jpg"), URL(fileURLWithPath: "/tmp/lake-3.jpg")])
        }
        let collections = (try? await store.read { try await $0.photoCollections() }) ?? []
        await snapshot("sheet-photo-collection", to: dir) {
            MacPhotoCollectionEditorSheet(store: store, editing: collections.first) { _ in }
        }
        if let card = collections.first(where: \.isHolidayCard),
           let page = try? await store.read({ try await $0.photoCollection(card.id) }) {
            await snapshot("sheet-card-kit", to: dir) {
                MacHolidayCardKitSheet(store: store, page: page) { _ in }
            }
            await snapshot("photos-at-home", to: dir, size: CGSize(width: 720, height: 300)) {
                MacPhotoAtHomeTilesShot(store: store, picks: MacPhotoAtHomeTilesShot.picks(page))
            }
        }

        // Settings' sheets
        await snapshot("sheet-invite", to: dir) { MacInviteLinkSheet(store: store) }
        await snapshot("sheet-side-by-side", to: dir) { MacSideBySideAdmitSheet(store: store, router: router) }
        let devices = (try? await store.read { try await $0.devices() }) ?? []
        if let device = devices.first(where: { $0.removedAt == nil && !$0.thisDevice }) {
            await snapshot("sheet-device", to: dir) {
                MacDeviceSettingsSheet(device: device, store: store, router: router)
            }
        }
        await MacSettingsSnapshots.capture(store: store, router: router, devices: devices) { name, view in
            await snapshot(name, to: dir) { view }
        }
        await snapshot("sheet-moving-out", to: dir) { MacMovingOutSheet(store: store, router: router, person: nil) }
        if let leaving = store.lists.people.first(where: { $0.id != store.me }) {
            await snapshot("sheet-moving-out-steps", to: dir) { MacMovingOutSheet(store: store, router: router, person: leaving.id) }
        }
    }

    /// Each Settings page in the app's own Settings window, opened as ⌘, opens it (its split view, its sidebar's
    /// search and its toolbar are the scene's), then the window closed again.
    @MainActor
    private func captureSettingsWindow(to dir: URL) async {
        let only = UserDefaults.standard.string(forKey: "HFMacSnapshotOnly") ?? ""
        let tabs = MacSettingsView.tabs.filter { tab in only.isEmpty || only.split(separator: ",").contains { "settings-\(tab)".contains($0) } }
        guard !tabs.isEmpty, let menu = NSApplication.shared.mainMenu?.items.first?.submenu,
              let item = menu.items.firstIndex(where: { $0.keyEquivalent == "," }) else { return }
        router.settingsTab = tabs[0]
        menu.performActionForItem(at: item)
        try? await Task.sleep(for: .milliseconds(1500))
        guard let window = NSApplication.shared.windows.first(where: { $0.isVisible && $0.identifier?.rawValue.contains("Settings") == true }) else { return }
        window.setContentSize(CGSize(width: MacSettingsView.windowWidth, height: 600))
        for tab in tabs {
            router.settingsTab = tab
            NSApplication.shared.activate()
            window.makeKeyAndOrderFront(nil)
            try? await Task.sleep(for: .milliseconds(1100))
            Self.writeWindow(window, to: dir.appendingPathComponent("settings-\(tab).png"))
        }
        window.close()
        try? await Task.sleep(for: .milliseconds(400))
    }

    /// Draws one view in a window of its own and writes it as a PNG.
    @MainActor
    private func snapshot<V: View>(_ name: String, to dir: URL, size: CGSize? = nil, wholeWindow: Bool = false, @ViewBuilder _ view: () -> V) async {
        // `-HFMacSnapshotOnly contact,photo` draws only the extras whose names hold one of those words.
        if let only = UserDefaults.standard.string(forKey: "HFMacSnapshotOnly"), !only.isEmpty,
           !only.split(separator: ",").contains(where: { name.contains($0) }) { return }
        // A sheet is drawn as a sheet, over a window, as the app shows it (its corners, its shadow, its own size).
        if name.hasPrefix("sheet-") {
            await snapshotSheet(name, to: dir, size: size) { view() }
            return
        }
        let host = NSHostingView(rootView: view().tint(MacPalette.controlOn).background(MacPalette.sheet))
        let window = NSWindow(
            contentRect: NSRect(origin: CGPoint(x: 80, y: 80), size: size ?? CGSize(width: 520, height: 400)),
            // A whole window (Settings) as the app's own windows are: its content under a clear titlebar.
            styleMask: wholeWindow ? [.titled, .fullSizeContentView] : [.titled],
            backing: .buffered,
            defer: false
        )
        if wholeWindow { window.titlebarAppearsTransparent = true }
        window.isReleasedWhenClosed = false
        window.appearance = NSApplication.shared.appearance
        window.contentView = host
        // In front and key, as a window someone is using draws: a window behind draws its switches, selection and
        // title greyed.
        NSApplication.shared.activate()
        window.makeKeyAndOrderFront(nil)
        try? await Task.sleep(for: .milliseconds(400))
        // A sheet says its own size; Settings and the ways in are given one.
        window.setContentSize(size ?? host.fittingSize)
        try? await Task.sleep(for: .milliseconds(800))
        // A split view's glass (Settings' sidebar) is drawn only in the window server's picture of the window.
        // The window server's own picture (what's on screen), less the titlebar for a sheet: the view's cached
        // drawing puts stray edges beside rounded shapes that the screen never shows.
        if wholeWindow { Self.writeWindow(window, to: dir.appendingPathComponent("\(name).png")) }
        else { Self.writeWindow(window, to: dir.appendingPathComponent("\(name).png"), dropTitlebar: true, fallback: host) }
        window.close()
    }

    /// Presents a view as a sheet over a window of its own and writes the sheet as a PNG.
    @MainActor
    private func snapshotSheet<V: View>(_ name: String, to dir: URL, size: CGSize?, @ViewBuilder _ view: () -> V) async {
        let shown = MacSnapshotSheetShown()
        let content = AnyView(view().tint(MacPalette.controlOn).background(MacPalette.paper)
            .frame(width: size?.width, height: size?.height))
        let host = NSHostingView(rootView: MacSnapshotSheetHost(shown: shown, content: content))
        let window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 1000, height: 820), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.appearance = NSApplication.shared.appearance
        window.contentView = host
        NSApplication.shared.activate()
        window.makeKeyAndOrderFront(nil)
        try? await Task.sleep(for: .milliseconds(1400))
        if let sheet = window.attachedSheet {
            Self.writeWindow(sheet, to: dir.appendingPathComponent("\(name).png"), fallback: sheet.contentView)
        }
        shown.on = false
        try? await Task.sleep(for: .milliseconds(500))
        window.close()
    }

    /// The whole window, its toolbar with it: the frame view holds the content and the titlebar.
    @MainActor
    private static func writeWindow(_ window: NSWindow, to url: URL, dropTitlebar: Bool = false, fallback: NSView? = nil) {
        // A window kept out of screenshots (the recovery words) draws blank in the window server's picture: its
        // view's own drawing is used instead.
        if window.sharingType == .none, let fallback {
            writePNG(of: fallback, to: url)
            return
        }
        // The window server's own picture of the window: glass (the sidebar, the inspector) only draws there. An
        // app may always picture its own windows. The call left the SDK in macOS 15, so it's looked up by name.
        typealias CreateImage = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
        if let sym = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImage") {
            let create = unsafeBitCast(sym, to: CreateImage.self)
            // Just this window (1 << 3), its frame without the shadow (1 << 0), at one pixel a point (1 << 4).
            if var image = create(.null, 1 << 3, UInt32(window.windowNumber), (1 << 0) | (1 << 4))?.takeRetainedValue() {
                if dropTitlebar {
                    let bar = Int((window.frame.height - window.contentLayoutRect.height).rounded())
                    if let cut = image.cropping(to: CGRect(x: 0, y: bar, width: image.width, height: image.height - bar)) { image = cut }
                }
                let rep = NSBitmapImageRep(cgImage: image)
                if let png = rep.representation(using: .png, properties: [:]) {
                    try? png.write(to: url)
                    return
                }
            }
        }
        guard let view = fallback ?? window.contentView?.superview ?? window.contentView else { return }
        writePNG(of: view, to: url)
    }

    /// `-HFMacSnapshotClicks "todo-click@820,300;event-click@700,420"`: clicks to make at a width (`-min` or `-wide`
    /// after the name keeps a click to that width), each in the window's points from its top-left.
    private static func snapshotClicks(_ suffix: String) -> [(String, CGPoint)] {
        let spec = UserDefaults.standard.string(forKey: "HFMacSnapshotClicks") ?? ""
        return spec.split(separator: ";").compactMap { part -> (String, CGPoint)? in
            let halves = part.split(separator: "@")
            guard halves.count == 2 else { return nil }
            let xy = halves[1].split(separator: ",").compactMap { Double($0) }
            guard xy.count == 2 else { return nil }
            var name = String(halves[0])
            for width in MacSnapshotSizes.all.map(\.suffix) where !width.isEmpty && name.hasSuffix(width) {
                guard width == suffix else { return nil }
                name = String(name.dropLast(width.count))
            }
            return (name, CGPoint(x: xy[0], y: xy[1]))
        }
    }

    /// A real click (down and up) through the app's event queue, at a point in the window from its top-left.
    @MainActor
    private static func click(_ window: NSWindow, at point: CGPoint) {
        let location = CGPoint(x: point.x, y: window.frame.height - point.y)
        for type in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
            if let event = NSEvent.mouseEvent(with: type, location: location, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                                              windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 1,
                                              pressure: type == .leftMouseDown ? 1 : 0) {
                NSApplication.shared.postEvent(event, atStart: false)
            }
        }
    }

    /// The window with what's open over it (a popover), as the screen shows them together.
    @MainActor
    private static func writeWithPopovers(_ window: NSWindow, to url: URL) {
        var frame = window.frame
        for other in NSApplication.shared.windows where other.isVisible && other !== window && String(describing: type(of: other)).contains("Popover") {
            frame = frame.union(other.frame)
        }
        let top = NSScreen.screens.first?.frame.maxY ?? frame.maxY
        let rect = CGRect(x: frame.minX, y: top - frame.maxY, width: frame.width, height: frame.height)
        typealias CreateImage = @convention(c) (CGRect, UInt32, UInt32, UInt32) -> Unmanaged<CGImage>?
        guard let sym = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "CGWindowListCreateImage") else { return }
        let create = unsafeBitCast(sym, to: CreateImage.self)
        // The windows on screen from this one up (1 << 1 | 1 << 3), at one pixel a point (1 << 4).
        guard let image = create(rect, (1 << 1) | (1 << 3), UInt32(window.windowNumber), 1 << 4)?.takeRetainedValue(),
              let png = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:]) else { return }
        try? png.write(to: url)
    }

    @MainActor
    private static func writePNG(of view: NSView, to url: URL) {
        view.layoutSubtreeIfNeeded()
        let bounds = view.bounds
        guard let rep = view.bitmapImageRepForCachingDisplay(in: bounds) else { return }
        view.cacheDisplay(in: bounds, to: rep)
        if let png = rep.representation(using: .png, properties: [:]) {
            try? png.write(to: url)
        }
    }
    #endif

    private func handleIncomingURL(_ url: URL) {
        // A CSV opened with Homefellow (or dropped on its icon): the address book's import, its preview first.
        if url.isFileURL {
            // A photo opened with Homefellow (or dropped on its icon): Save to Photos, with any others that come with it.
            if IncomingShare.kind(of: url) == .image {
                if store.phase == .opening {
                    waitingPhotos.append(url)
                    return
                }
                guard store.phase == .member, !store.setupUnderway, store.status?.personNeeded != true else { return }
                guard store.deviceApps.settings.contains(.photos) else { return }
                sharedPhotos = MacSharedPhotos.adding(url, to: sharedPhotos)
                return
            }
            guard IncomingShare.kind(of: url) == .csv else { return }
            if store.phase == .opening {
                router.waitingCSV = url
                return
            }
            guard store.phase == .member, store.status?.personNeeded != true else { return }
            guard store.deviceApps.settings.contains(.contacts) else { return }
            router.sharedCSV = MacSharedFile(url: url)
            return
        }
        // An invite (homefellow://join?invite=… or https://homefellow.org/join#…): joining takes it and joins by
        // itself; a Mac already in the household says so once.
        guard let parsed = MacIncomingLink.invite(url) else { return }
        if store.phase == .member, !store.setupUnderway, store.status?.personNeeded != true {
            router.showToast(MacSetupWords.alreadyIn(store.household?.name))
            return
        }
        router.pendingInviteURL = parsed.invite
    }
}

extension View {
    /// A screen with no window chrome of its own (setup, opening, removed): drawn to the window's top edge, with no
    /// title and no toolbar ground, as before there's a household.
    func macFullWindow() -> some View {
        self
            .ignoresSafeArea(.all, edges: .top)
            .toolbar(removing: .title)
            .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
    }
}

/// Switches cleanly between Opening, Setup/Join/Recover, Removed/NeedsInvite, and the main macOS shell.
struct MacRootView: View {
    let store: HomeStore
    @Bindable var router: MacRouter
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.openSettings) private var openSettings

    var body: some View {
        ZStack {
            // One branch for all of setup, so the window keeps its place as the Mac comes to belong part-way
            // (started, joined, recovered): setup stays until its last step, and on "Which one are you?" until it's
            // answered, closed and opened again too.
            if Self.showsSetup(phase: store.phase, underway: store.setupUnderway, personNeeded: store.status?.personNeeded == true) {
                MacSetupView(store: store, router: router)
                    .macFullWindow()
                    .transition(.opacity)
            } else {
                switch store.phase {
                case .opening:
                    EmptyView()
                case .needsInvite:
                    MacRestoredView(store: store, router: router)
                        .macFullWindow()
                        .transition(.opacity)
                case .removed:
                    MacRemovedView(store: store, router: router)
                        .macFullWindow()
                        .transition(.opacity)
                case .failed(let reason):
                    MacFailedView(reason: reason, store: store)
                        .macFullWindow()
                        .transition(.opacity)
                case .notSetUp, .recovering, .member:
                    MacShellView(store: store, router: router)
                        .id(store.accessGeneration)
                        .transition(.opacity)
                }
            }
            // The launch window stays over the household's first place until that place has laid out what it first
            // shows (Today's reads, its inspector), then gives way in one dissolve: nothing assembles under it.
            if Self.holdsLaunch(phase: store.phase, setup: Self.showsSetup(phase: store.phase, underway: store.setupUnderway,
                                                                           personNeeded: store.status?.personNeeded == true),
                                placeReady: router.placeReady) {
                MacOpeningView()
                    .macFullWindow()
                    .zIndex(1)
                    .transition(reduceMotion ? .opacity : .asymmetric(
                        insertion: .identity,
                        removal: .opacity.combined(with: .scale(scale: 1.03))
                    ))
            }
        }
        .background(MacPalette.sheet)
        .animation(
            reduceMotion ? .easeInOut(duration: 0.2) : .timingCurve(0.3, 0.7, 0.2, 1, duration: 0.45),
            value: store.phase
        )
        .animation(
            reduceMotion ? .easeInOut(duration: 0.2) : .timingCurve(0.3, 0.7, 0.2, 1, duration: 0.45),
            value: router.placeReady
        )
        // Held only between the launch window and the household's first place: whatever else shows first (setup, a
        // removed household), the place comes after it at once.
        .onChange(of: "\(store.phase)|\(Self.showsSetup(phase: store.phase, underway: store.setupUnderway, personNeeded: store.status?.personNeeded == true))",
                  initial: true) { _, _ in
            let setup = Self.showsSetup(phase: store.phase, underway: store.setupUnderway, personNeeded: store.status?.personNeeded == true)
            if store.phase != .opening, !Self.holdsLaunch(phase: store.phase, setup: setup, placeReady: false) { router.placeReady = true }
        }
        .task(id: store.phase) {
            // Never held for long: a place that doesn't say it's ready shows after a moment anyway.
            guard store.phase != .opening, !router.placeReady else { return }
            try? await Task.sleep(for: .seconds(Self.longestLaunchHold))
            router.placeReady = true
        }
        // A click on the "Jo's iPhone joined the Riveras." notification (the Core's Reminders posts `.openPhones`):
        // the Settings window, on People and devices.
        .onReceive(NotificationCenter.default.publisher(for: .openPhones)) { _ in
            guard store.phase == .member else { return }
            router.settingsTab = MacJoinedNotice.tab
            NSApplication.shared.activate()
            openSettings()
        }
    }
    /// The most the launch window waits over the household's first place for it to say it's ready.
    static let longestLaunchHold = 1.5

    /// Whether the launch window shows: while the store opens, and over the household's place (not setup's) until the
    /// place is ready or the wait is over.
    static func holdsLaunch(phase: Phase, setup: Bool, placeReady: Bool) -> Bool {
        if phase == .opening { return true }
        guard !setup else { return false }
        switch phase {
        case .notSetUp, .recovering, .member: return !placeReady
        default: return false
        }
    }

    /// Whether the household's own window (the shell, with its sidebar) is what shows: a Mac that belongs, past setup.
    static func showsShell(phase: Phase, underway: Bool, personNeeded: Bool) -> Bool {
        phase == .member && !showsSetup(phase: phase, underway: underway, personNeeded: personNeeded)
    }

    /// Whether setup's window shows: before there's a household, while recovering, and for a Mac that belongs while
    /// setup is under way or it hasn't said who it is.
    static func showsSetup(phase: Phase, underway: Bool, personNeeded: Bool) -> Bool {
        switch phase {
        case .notSetUp, .recovering: true
        case .member: underway || personNeeded
        default: false
        }
    }
}

private struct MacOpeningView: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var revealed = false

    var body: some View {
        ZStack {
            MacPalette.night.ignoresSafeArea()

            // The iPhone's launch: the crane on the night ground, nothing written under it.
            MacCraneMark(width: 108, color: MacPalette.cream)
                .opacity(revealed ? 1 : 0.85)
                .accessibilityLabel("Homefellow")
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .onAppear {
            if reduceMotion {
                revealed = true
            } else {
                withAnimation(.easeOut(duration: 0.5)) {
                    revealed = true
                }
            }
        }
    }
}

#if DEBUG
/// The sizes the walk-through draws a window at, each with the word its pictures' names end in: as a new window
/// opens (no word), at the window's least (`-min`) and wide (`-wide`), so every place is seen from its tightest to
/// its roomiest. `-HFMacSnapshotSizes "min:900x640,:1240x800,wide:1520x920,ultra:1900x1000"` draws at others (a
/// word before the colon is the suffix, after a hyphen).
enum MacSnapshotSizes {
    /// A wide window: a 14-inch MacBook's screen, nearly filled.
    static let wide = CGSize(width: 1520, height: 920)

    static var all: [(suffix: String, size: CGSize)] {
        let given = (UserDefaults.standard.string(forKey: "HFMacSnapshotSizes") ?? "").split(separator: ",").compactMap { part -> (String, CGSize)? in
            let halves = part.split(separator: ":", omittingEmptySubsequences: false)
            guard halves.count == 2 else { return nil }
            let wh = halves[1].split(separator: "x").compactMap { Double($0) }
            guard wh.count == 2 else { return nil }
            return (halves[0].isEmpty ? "" : "-" + halves[0], CGSize(width: wh[0], height: wh[1]))
        }
        if !given.isEmpty { return given.map { (suffix: $0.0, size: $0.1) } }
        return [("", MacWindowBounds.opens), ("-min", MacWindowBounds.least), ("-wide", wide)]
    }
}

/// Whether the walk-through's sheet is up.
@MainActor @Observable
final class MacSnapshotSheetShown {
    var on = true
}

/// An empty window that shows the walk-through's sheet over it.
struct MacSnapshotSheetHost: View {
    @Bindable var shown: MacSnapshotSheetShown
    let content: AnyView

    var body: some View {
        MacPalette.paper
            .sheet(isPresented: $shown.on) { content }
    }
}
#endif
