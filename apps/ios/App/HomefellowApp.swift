import BackgroundTasks
import UIKit
import SwiftUI

// The app: opens the household, keeps in step on launch, when it comes to the front, after every change and when
// the system gives background time, and puts up the place this phone's state calls for. The window and its root
// controller are the app's own (`SceneDelegate`, `AppRootController`), so the root can name the status bar's ink on
// public API (App/StatusBarInk.swift).

/// The household and where the app is, made once for the app's one window.
@MainActor
@Observable
final class AppModel {
    #if DEBUG && targetEnvironment(simulator)
    // Only the opt-in installed preview tests can replace the in-memory household.
    fileprivate(set) static var shared = AppModel()
    #else
    static let shared = AppModel()
    #endif

    let store: HomeStore
    private(set) var router = Router()
    /// The window's scene: active, inactive or in the background, given to every screen as `scenePhase`.
    var phase: ScenePhase = .inactive

    private convenience init() {
        #if DEBUG
        let options = LaunchOptions.current
        self.init(store: options.preview ? HomeStore(runner: PreviewRunner(empty: options.previewEmpty), preview: true) : HomeStore.open())
        #else
        self.init(store: HomeStore.open())
        #endif
    }

    init(store: HomeStore) {
        self.store = store
        store.showMergeUndo = { [weak self] text, undo in self?.router.show(text, undo: undo) }
        store.accessDidChange = { [weak self] in
            guard let self else { return }
            // The old tab view may be replaced before its change observer runs.
            PageReadAhead.clear()
            router = Router()
            HomeNav.shared.clearAdditions()
            HomeNav.shared.formKind = nil
            TodayModel.accessChanged()
            ScreenModel.accessChanged()
            RestingPhotosStore.shared.accessChanged()
            if !self.store.isPreview { AskReadyKeeper.shared.accessChanged(self.store) }
        }
    }

    /// The scene became active, inactive or went to the background.
    func phaseChanged(to now: ScenePhase) {
        let was = phase
        phase = now
        guard now != was else { return }
        switch now {
        case .active:
            Task { await store.cameToFront() }
            Incoming.takeInbox(store: store, router: router)
        case .background: AppDelegate.scheduleRefresh()
        default: break
        }
    }

    func launch() async {
        await store.refresh()
        Incoming.householdOpened(store: store, router: router)
        AskReadyKeeper.shared.start(store)
        #if DEBUG
        let options = LaunchOptions.current
        if UserDefaults.standard.bool(forKey: "HFResetHousehold") || UserDefaults.standard.string(forKey: "HFJoinInvite") != nil {
            await DemoEvents.prepareDebugHousehold(store)
        } else if let mailbox = options.seedMailbox, store.phase == .notSetUp {
            do {
                try await RiverasSeed.run(store, mailbox: mailbox)
                // A fuller day for the family screen to show.
                if ScreenMode.debugSwitch { try await ScreenSeed.run(store) }
                // A household a real one's size, to measure against.
                if UserDefaults.standard.bool(forKey: "HFSeedBig") {
                    do { try await HomeBigSeed.run(store) } catch { HomeBigSeed.step("failed: %@", String(describing: error)); throw error }
                }
                if let inviteOut = UserDefaults.standard.string(forKey: "HFWriteInvite"), !inviteOut.isEmpty {
                    let (invite, _) = try await store.core.invite(adult: true, copy: true)
                    _ = try? await store.core.sync()
                    try Data(invite.utf8).write(to: URL(fileURLWithPath: inviteOut), options: .atomic)
                }
                // Tells the harness the Riveras are set up.
                let support = try FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
                try Data().write(to: support.appendingPathComponent("seeded"))
            } catch {
                NSLog("Homefellow: setting the Riveras up failed: %@", String(describing: error))
            }
        }
        let preview = store.core.runner as? PreviewRunner
        if let place = preview?.input.place ?? options.place {
            router.go(to: place)
            // For an installed preview test, start the stack on the requested page.
            // The normal deferred lookup in HomeScreen still handles an unread list.
            if options.preparePreview {
                HomeDebug.openRequestedPage(in: store, router: router)
            }
            Task { await PlaceMark.markShown(place, store: store, router: router) }
        }
        #endif
        // A phone or iPad from before devices said their kind says it once.
        await store.sayDeviceTypeIfUnknown()
        store.calendars.watch()
        await store.calendars.finishWrites()
        await store.calendars.readSwitchedOn()
        await store.syncNow()
    }
}

/// The app's one SwiftUI view, hosted by the window's root controller.
struct AppRoot: View {
    let app: AppModel

    #if DEBUG
    // Mount the named in-memory fixture only once the store and route agree.
    // Otherwise the initial tab change, page push and launch fade can overlap.
    @State private var preparingPreview = LaunchOptions.current.preparePreview

    @ViewBuilder private var content: some View {
        if LaunchOptions.current.preparePreview {
            ZStack {
                if !preparingPreview {
                    RootView()
                        #if targetEnvironment(simulator)
                        .onAppear {
                            guard let session = InstalledPreviewSession.current else { return }
                            // Publish after the root has mounted, not from the task that creates it.
                            DispatchQueue.main.async { session.ready(app) }
                        }
                        #endif
                }
            }
        } else {
            RootView()
        }
    }
    #else
    private var content: some View { RootView() }
    #endif

    var body: some View {
        content
            // Frames dropped and main-thread time, over every screen, with `-HFFrameMeter YES`.
            .frameMeter()
            .environment(app.store)
            .environment(app.router)
            .environment(\.photoLoader, app.store.photoLoader)
            .environment(\.photosVersion, app.store.photosVersion)
            .environment(\.scenePhase, app.phase)
            .tint(Palette.ink)
            .task {
                WakingDelegate.store = app.store
                Waking.shared.start()
                await app.launch()
                #if DEBUG
                if preparingPreview { preparingPreview = false }
                #endif
            }
            // Opened before the first unlock since a restart: try again once the Keychain can be read.
            .onReceive(NotificationCenter.default.publisher(for: UIApplication.protectedDataDidBecomeAvailableNotification)) { _ in
                Task { await app.store.reopenIfFailed() }
            }
            .onReceive(NetworkWatch.shared.cameBack) { _ in app.store.networkCameBack() }
    }
}

/// The app's delegate: its one scene, background time, pushes, a download finished with the app closed, and the menu
/// bar's commands on an iPad (or an iPhone) with a keyboard.
@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    /// Push tokens and background pushes, for waking (Core/Phone/Waking.swift).
    private let waking = WakingDelegate()

    func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        // Before any split view is made: an inspector left open when the app was last closed isn't brought back as an
        // empty column (ipad-008).
        WideShell.forgetSplitColumns()
        BarBacking.apply()
        BGTaskScheduler.shared.register(forTaskWithIdentifier: Self.refreshTask, using: nil) { task in
            let work = Task { @MainActor in
                let store = AppModel.shared.store
                await store.backgroundRefresh()
                // A goal reached on another device while this one was closed is told now.
                await RewardsTold.look(store)
                Self.scheduleRefresh()
                task.setTaskCompleted(success: true)
            }
            task.expirationHandler = { work.cancel() }
        }
        return true
    }

    func application(_ application: UIApplication, configurationForConnecting session: UISceneSession,
                     options: UIScene.ConnectionOptions) -> UISceneConfiguration {
        let configuration = UISceneConfiguration(name: nil, sessionRole: session.role)
        configuration.delegateClass = SceneDelegate.self
        return configuration
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
        waking.application(application, didRegisterForRemoteNotificationsWithDeviceToken: token)
    }

    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        waking.application(application, didFailToRegisterForRemoteNotificationsWithError: error)
    }

    // Only the wake signal crosses to the main actor. All changes come from the ordinary sync round.
    func application(_ application: UIApplication, didReceiveRemoteNotification _: [AnyHashable: Any],
                     fetchCompletionHandler finish: @escaping (UIBackgroundFetchResult) -> Void) {
        Task { @MainActor in
            finish(await WakingDelegate.receivePush())
        }
    }

    /// Ask's small model downloading with the app closed: iOS wakes the app to hand over the finished file.
    func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String,
                     completionHandler: @escaping () -> Void) {
        guard identifier == ModelDownloader.sessionID else { completionHandler(); return }
        Task { @MainActor in
            await ModelDownloader.shared.finishBackgroundEvents()
            completionHandler()
        }
    }

    /// The background task's identifier (Info.plist's BGTaskSchedulerPermittedIdentifiers).
    nonisolated static let refreshTask = AppStorage.namespace + ".refresh"

    /// Asks for background time in a while; iOS decides when.
    nonisolated static func scheduleRefresh() {
        let request = BGAppRefreshTaskRequest(identifier: refreshTask)
        request.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
        try? BGTaskScheduler.shared.submit(request)
    }

    // MARK: The menu bar

    override func buildMenu(with builder: UIMenuBuilder) {
        super.buildMenu(with: builder)
        guard builder.system == .main else { return }
        builder.replaceChildren(ofMenu: .preferences) { _ in
            [UIKeyCommand(title: "Settings…", action: #selector(openSettings(_:)), input: ",", modifierFlags: .command)]
        }
        builder.insertChild(UIMenu(options: .displayInline, children: [
            UIKeyCommand(title: "New Event…", action: #selector(newEvent(_:)), input: "e", modifierFlags: [.command, .shift]),
            UIKeyCommand(title: "New To-Do…", action: #selector(newTodo(_:)), input: "t", modifierFlags: [.command, .shift]),
            UIKeyCommand(title: "Catch Up Now", action: #selector(catchUp(_:)), input: "r", modifierFlags: .command),
        ]), atStartOfMenu: .file)
        let places = KeyboardCommands.places.enumerated().map { n, place in
            UIKeyCommand(title: place.title, action: #selector(goTo(_:)), input: "\(n + 1)", modifierFlags: .command, propertyList: n)
        }
        builder.insertSibling(UIMenu(title: "Go", children: places), afterMenu: .view)
    }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        let store = AppModel.shared.store
        switch action {
        case #selector(openSettings(_:)), #selector(catchUp(_:)): return KeyboardCommands.inTabs(store)
        case #selector(newEvent(_:)), #selector(newTodo(_:)): return KeyboardCommands.adds(store)
        case #selector(goTo(_:)):
            guard KeyboardCommands.inTabs(store), let n = (sender as? UICommand)?.propertyList as? Int,
                  KeyboardCommands.places.indices.contains(n) else { return false }
            return true
        default: return super.canPerformAction(action, withSender: sender)
        }
    }

    @objc private func openSettings(_ sender: Any?) { KeyboardCommands.openSettings(AppModel.shared.router) }
    @objc private func newEvent(_ sender: Any?) { AppModel.shared.router.present(.newEvent(day: nil)) }
    @objc private func newTodo(_ sender: Any?) { AppModel.shared.router.present(.newTodo(beforeEvent: nil)) }
    @objc private func catchUp(_ sender: Any?) { Task { await AppModel.shared.store.syncNow() } }
    @objc private func goTo(_ sender: Any?) {
        guard let n = (sender as? UICommand)?.propertyList as? Int, KeyboardCommands.places.indices.contains(n) else { return }
        let router = AppModel.shared.router
        router.sheet = nil
        router.choose(.place(KeyboardCommands.places[n].place))
    }
}

/// The app's one window: its root is `AppRootController`, so the status bar's ink is the app's to name. Links and web
/// invites the scene is opened with go to `Incoming`; the scene's phase goes to every screen.
final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?

    func scene(_ scene: UIScene, willConnectTo session: UISceneSession, options: UIScene.ConnectionOptions) {
        guard let windowScene = scene as? UIWindowScene else { return }
        let app = AppModel.shared
        // Connected in the background (the system woke the app for a refresh or a push): the phase says so.
        app.phaseChanged(to: windowScene.activationState == .background ? .background : .inactive)
        let root = AppRootController(rootView: AppRoot(app: app))
        let window = UIWindow(windowScene: windowScene)
        window.rootViewController = root
        StatusBarInk.shared.attach(root)
        self.window = window
        #if DEBUG && targetEnvironment(simulator)
        InstalledPreviewSession.current?.window = window
        #endif
        window.makeKeyAndVisible()
        for context in options.urlContexts { Incoming.open(context.url, store: app.store, router: app.router) }
        for activity in options.userActivities { self.scene(scene, continue: activity) }
    }

    /// A CSV opened from Files, or what Share → Homefellow handed over, or an invite link (App/Incoming.swift).
    func scene(_ scene: UIScene, openURLContexts contexts: Set<UIOpenURLContext>) {
        let app = AppModel.shared
        for context in contexts { Incoming.open(context.url, store: app.store, router: app.router) }
    }

    /// A web invite link (https://homefellow.org/join…), through the associated domain.
    func scene(_ scene: UIScene, continue activity: NSUserActivity) {
        guard activity.activityType == NSUserActivityTypeBrowsingWeb, let url = activity.webpageURL else { return }
        let app = AppModel.shared
        Incoming.openWeb(url, store: app.store, router: app.router)
    }

    func sceneDidBecomeActive(_ scene: UIScene) { AppModel.shared.phaseChanged(to: .active) }
    func sceneWillResignActive(_ scene: UIScene) { AppModel.shared.phaseChanged(to: .inactive) }
    func sceneWillEnterForeground(_ scene: UIScene) { AppModel.shared.phaseChanged(to: .inactive) }
    func sceneDidEnterBackground(_ scene: UIScene) { AppModel.shared.phaseChanged(to: .background) }
}

#if DEBUG && targetEnvironment(simulator)
/// The UI runner supplies a fresh name on launch. No listener in an ordinary preview,
/// a device build or a real household. Darwin notifications carry no household data.
@MainActor
private final class InstalledPreviewSession {
    /// No arbitrary routes, launch settings, empty household, authentication or persistence cases.
    private enum Fixture: String, CaseIterable {
        case groceries, home
        case dog = "add-dog", fridge = "add-fridge-remind"
        case search = "home-search-furnace", furnace = "page-furnace", honda = "page-honda"
        case biscuit = "page-biscuit-service"

        var allApps: Bool { self == .groceries }
    }

    static let current: InstalledPreviewSession? = {
        let options = LaunchOptions.current
        let store = AppModel.shared.store
        guard options.preparePreview, !options.previewEmpty, options.seedMailbox == nil,
              store.isPreview, let runner = store.core.runner as? PreviewRunner,
              let fixture = Fixture(rawValue: runner.input.place ?? ""), runner.input.allApps == fixture.allApps,
              !fixture.allApps || UIDevice.current.userInterfaceIdiom == .phone else { return nil }
        let key = fixture == .groceries ? "HF_GROCERY_SESSION_ID" : "HF_HOUSEHOLD_SESSION_ID"
        guard let id = ProcessInfo.processInfo.environment[key], UUID(uuidString: id) != nil else { return nil }
        return InstalledPreviewSession(id: id, initial: fixture)
    }()

    weak var window: UIWindow?
    private let name: String
    private var generation = 0
    private var loading = true

    private init(id: String, initial: Fixture) {
        name = "org.homefellow.preview.\(id)"
        // The process keeps its own set of launch flags and a fixed list of compatible fixtures.
        for fixture in Fixture.allCases where fixture.allApps == initial.allApps {
            let request = "\(name).reset.\(fixture.rawValue)"
            CFNotificationCenterAddObserver(CFNotificationCenterGetDarwinNotifyCenter(), nil, { _, _, key, _, _ in
                guard let key else { return }
                let request = key.rawValue as String
                DispatchQueue.main.async { InstalledPreviewSession.current?.reset(request) }
            }, request as CFString, nil, .deliverImmediately)
        }
    }

    private func reset(_ request: String) {
        let old = AppModel.shared
        guard !loading, old.store.isPreview, let window, window.isKeyWindow,
              let previous = old.store.core.runner as? PreviewRunner,
              let fixture = Fixture.allCases.first(where: { request == "\(name).reset.\($0.rawValue)" }),
              fixture.allApps == previous.input.allApps else { return }
        loading = true
        generation += 1
        window.endEditing(true)
        window.rootViewController?.dismiss(animated: false)
        window.rootViewController = nil
        // Clear the same household-scoped caches as an access change. Replace both
        // the preview runner and the view tree, including drafts and navigation.
        old.store.accessDidChange?()
        // Debug launch instructions can outlive an interrupted sheet or a deferred page push.
        HomeDebug.search = nil
        HomeDebug.openName = nil
        HomeDebug.pageSheet = nil
        HomeDebug.addName = nil
        HomeDebug.addKind = nil
        HomeDebug.addMore = false
        AddDebug.query = nil
        AddDebug.setup = nil
        let input = PreviewInput(place: fixture.rawValue, allApps: fixture.allApps)
        let app = AppModel(store: HomeStore(runner: PreviewRunner(input: input), preview: true))
        AppModel.shared = app
        app.phaseChanged(to: old.phase)
        StatusBarInk.shared.launch = true
        StatusBarInk.shared.tabs = nil
        let root = AppRootController(rootView: AppRoot(app: app))
        window.rootViewController = root
        StatusBarInk.shared.attach(root)
    }

    func ready(_ app: AppModel) {
        guard loading, app === AppModel.shared, app.store.isPreview,
              let runner = app.store.core.runner as? PreviewRunner, let place = runner.input.place else { return }
        loading = false
        let reply = CFNotificationName(rawValue: "\(name).ready.\(generation).\(place)" as CFString)
        CFNotificationCenterPostNotification(CFNotificationCenterGetDarwinNotifyCenter(), reply, nil, nil, true)
    }
}
#endif

/// What the app was launched with. In debug builds only: `-HFPreview YES` (or `-HFDemoFamily YES`, the demo videos'
/// name for it) uses the Riveras in memory (no mailbox; `-HFPreviewEmpty YES` a phone with no household),
/// `-HFSeedMailbox <address>` sets the Riveras up through the real core, `-HFPlace <name>` opens a place any area
/// knows (App/Places.swift; `screen` or `screen-*` also turns the family screen on), and `-HFMailbox` overrides
/// where households start. `-HFDemoEvents` (Core/DemoEvents.swift) logs what happens for the demo videos. A release
/// build reads none of them.
struct LaunchOptions {
    var preview = false
    var previewEmpty = false
    var seedMailbox: String?
    var place: String?
    /// The mailbox households start at: the build setting (Info.plist's HFMailboxAddress).
    var mailbox: String?

    #if DEBUG
    var preparePreview = false
    #endif

    static let current: LaunchOptions = {
        var o = LaunchOptions()
        let built = Bundle.main.object(forInfoDictionaryKey: "HFMailboxAddress") as? String
        o.mailbox = built?.isEmpty == false ? built : nil
        #if DEBUG
        let d = UserDefaults.standard
        o.preview = d.bool(forKey: "HFPreview") || d.bool(forKey: "HFDemoFamily")
        o.previewEmpty = d.bool(forKey: "HFPreviewEmpty")
        o.seedMailbox = d.string(forKey: "HFSeedMailbox")
        o.place = d.string(forKey: "HFPlace")
        o.preparePreview = o.preview && o.place != nil && ProcessInfo.processInfo.environment["HFPreviewAtPlace"] == "1"
        if AppleChannel.current.independent == nil {
            o.mailbox = d.string(forKey: "HFMailbox") ?? o.mailbox
        }
        #endif
        return o
    }()
}

/// Every navigation bar, a sheet's included, gets a ground of the sheet's colour once something scrolls under it,
/// so rows never show through behind a title; at rest it's clear. A screen with a painting under its bar sets
/// its own (clear) background, which this doesn't touch.
enum BarBacking {
    @MainActor
    static func apply() {
        let scrolled = UINavigationBarAppearance()
        scrolled.configureWithOpaqueBackground()
        scrolled.backgroundColor = UIColor(Palette.sheet)
        scrolled.shadowColor = UIColor(Palette.hairline)
        let atRest = UINavigationBarAppearance()
        atRest.configureWithTransparentBackground()
        for a in [scrolled, atRest] {
            a.titleTextAttributes = titleAttributes
            a.largeTitleTextAttributes = largeTitleAttributes
            if #available(iOS 26, *) {
                // The line under a title ("Catching up"), in ink 2: never the system's own olive or periwinkle.
                a.subtitleTextAttributes = subtitleAttributes
                a.largeSubtitleTextAttributes = largeSubtitleAttributes
            }
        }
        let bar = UINavigationBar.appearance()
        // Back's chevron in ink like the bar's words beside it (Edit), never the glass's own warm black.
        bar.tintColor = UIColor(Palette.ink)
        bar.standardAppearance = scrolled
        bar.compactAppearance = scrolled
        bar.scrollEdgeAppearance = atRest
        // The tab bar's places in one navy family: the chosen one in ink (the app's tint), the others in ink too,
        // never the system's warm black.
        UITabBar.appearance().unselectedItemTintColor = UIColor(Palette.ink)
        // A chosen segment is ink with the sheet's colour for its words (cream with navy words in dark), as the
        // guide names it, never the system's white or dull grey pill.
        let segments = UISegmentedControl.appearance()
        segments.selectedSegmentTintColor = UIColor(Palette.ink)
        let segmentFont = UIFont(name: TypeStyle.item.face, size: 15) ?? .systemFont(ofSize: 15, weight: .medium)
        segments.setTitleTextAttributes([.foregroundColor: UIColor(Palette.sheet), .font: segmentFont], for: .selected)
        segments.setTitleTextAttributes([.foregroundColor: UIColor(Palette.ink), .font: segmentFont], for: .normal)
        // In a toolbar's glass (the iPad's Calendar) the system draws its own light selection: words in ink there,
        // never the sheet's colour on it.
        let inBar = UISegmentedControl.appearance(whenContainedInInstancesOf: [UINavigationBar.self])
        inBar.setTitleTextAttributes([.foregroundColor: UIColor(Palette.ink), .font: segmentFont], for: .selected)
    }

    /// The line under an inline title, in ink 2 (one colour object, so a screen's own copy can be checked against it).
    static let ink2 = UIColor(Palette.ink2)
    static let subtitleAttributes: [NSAttributedString.Key: Any] = {
        let small = UIFont(name: TypeStyle.small.face, size: TypeStyle.small.size) ?? .systemFont(ofSize: 13)
        return [.font: UIFontMetrics(forTextStyle: .footnote).scaledFont(for: small), .foregroundColor: ink2]
    }()

    /// Under a large Gloock title, Onest Body in ink 2, on the large title's own edge (its 4 pt indent), a little
    /// clear of the Gloock above it rather than jammed 2 pt under it.
    static let largeSubtitleAttributes: [NSAttributedString.Key: Any] = {
        let body = UIFont(name: TypeStyle.body.face, size: TypeStyle.body.size) ?? .systemFont(ofSize: 15)
        let scaled = UIFontMetrics(forTextStyle: .subheadline).scaledFont(for: body)
        let under = NSMutableParagraphStyle()
        under.firstLineHeadIndent = Space.margin - 16
        under.headIndent = Space.margin - 16
        under.minimumLineHeight = scaled.lineHeight + Space.xxs
        under.maximumLineHeight = scaled.lineHeight + Space.xxs
        return [.font: scaled, .foregroundColor: ink2, .paragraphStyle: under]
    }()

    /// An inline title: Onest SemiBold in ink (cream in dark), as every other heading, never the system's black SF.
    static var titleAttributes: [NSAttributedString.Key: Any] {
        let font = UIFont(name: TypeStyle.heading.face, size: 17) ?? .systemFont(ofSize: 17, weight: .semibold)
        return [.font: UIFontMetrics(forTextStyle: .headline).scaledFont(for: font), .foregroundColor: UIColor(Palette.ink)]
    }

    /// A large title: Gloock Display in ink, the screen's one Gloock, its first letter on the content's 20 pt margin
    /// (the bar's own margin is 16).
    static var largeTitleAttributes: [NSAttributedString.Key: Any] {
        let font = UIFont(name: TypeStyle.display.face, size: TypeStyle.display.size) ?? .systemFont(ofSize: 34, weight: .bold)
        let indent = NSMutableParagraphStyle()
        indent.firstLineHeadIndent = Space.margin - 16
        indent.headIndent = Space.margin - 16
        return [.font: UIFontMetrics(forTextStyle: .largeTitle).scaledFont(for: font), .foregroundColor: UIColor(Palette.ink), .paragraphStyle: indent]
    }
}

/// Keeps a screen's navigation titles in the app's faces: SwiftUI builds a screen's own bar appearance afresh when it
/// customises the bar (its colour scheme, its background), and that copy dropped `BarBacking`'s fonts, so some large
/// titles came out in the system's bold black. Put on every screen with a bar; it puts the fonts back on the screen's
/// own appearances as the screen appears (never on every layout or update, which fed back into SwiftUI's own and held
/// the screen busy).
struct BarTitleFaces: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> Styler { Styler() }
    func updateUIViewController(_ vc: Styler, context: Context) {}

    final class Styler: UIViewController {
        override func loadView() { view = UIView(); view.isUserInteractionEnabled = false; view.backgroundColor = .clear }
        override func viewWillAppear(_ animated: Bool) { super.viewWillAppear(animated); restyle() }
        override func viewDidAppear(_ animated: Bool) { super.viewDidAppear(animated); restyle() }

        func restyle() {
            // The screen's own controller: the ancestor the navigation controller holds.
            var vc: UIViewController? = parent
            while let v = vc, v.navigationController == nil || !(v.navigationController?.viewControllers.contains(v) ?? false) { vc = v.parent }
            guard let screen = vc else { return }
            let item = screen.navigationItem
            func fixed(_ a: UINavigationBarAppearance?) -> UINavigationBarAppearance? {
                guard let a else { return nil }
                let font = a.largeTitleTextAttributes[.font] as? UIFont
                var subtitleOff = false
                if #available(iOS 26, *) {
                    // The line under an inline title ("Wednesday") in ink 2, never the system's olive or periwinkle.
                    subtitleOff = (a.subtitleTextAttributes[.foregroundColor] as? UIColor) !== BarBacking.ink2
                }
                guard font?.fontName != TypeStyle.display.face || subtitleOff else { return nil }
                let copy = a.copy()
                copy.largeTitleTextAttributes = BarBacking.largeTitleAttributes
                copy.titleTextAttributes = BarBacking.titleAttributes
                if #available(iOS 26, *) {
                    copy.subtitleTextAttributes = BarBacking.subtitleAttributes
                    copy.largeSubtitleTextAttributes = BarBacking.largeSubtitleAttributes
                }
                return copy
            }
            if let a = fixed(item.standardAppearance) { item.standardAppearance = a }
            if let a = fixed(item.scrollEdgeAppearance) { item.scrollEdgeAppearance = a }
            if let a = fixed(item.compactAppearance) { item.compactAppearance = a }
            if let bar = screen.navigationController?.navigationBar {
                if let a = fixed(bar.standardAppearance) { bar.standardAppearance = a }
                if let a = fixed(bar.scrollEdgeAppearance) { bar.scrollEdgeAppearance = a }
            }
        }
    }
}

/// The menu bar's commands and their shortcuts (`AppDelegate.buildMenu`), as the Mac has them where the iPad can:
/// Settings… (⌘,), File's New Event… (⇧⌘E), New To-Do… (⇧⌘T) and Catch Up Now (⌘R), and a Go menu with the five places
/// (⌘1 to ⌘5). Only while the app's tabs are on screen (never in setup or on a family screen); a child's device doesn't
/// add events or to-dos.
enum KeyboardCommands {
    @MainActor static func inTabs(_ store: HomeStore) -> Bool {
        store.phase == .member && !store.setupUnderway && !ScreenMode.isOn(store)
    }

    @MainActor static func adds(_ store: HomeStore) -> Bool { inTabs(store) && !store.cannotChange }

    /// ⌘, opens Settings, as on a Mac.
    static let settingsShortcut = KeyboardShortcut(",", modifiers: .command)

    /// Settings, over whatever sheet was open.
    @MainActor static func openSettings(_ router: Router) { router.present(.settings) }

    static let places: [(title: String, place: Place)] = Place.phone.map { ($0.navigationItem.name, $0) }
}
