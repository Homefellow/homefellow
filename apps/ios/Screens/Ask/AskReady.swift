import Foundation

// Ask is ready by the time someone opens it: as soon as this phone has a household, the default small model
// downloads on its own (Wi-Fi only, not in Low Data Mode, leaving at least 2 GB free), carries on with the app
// closed, and becomes what Ask uses when it's here; then the model is loaded while the app is in front. No prompt.
// It waits quietly when it can't start and tries again when that changes. Nothing happens for a household that
// pointed Ask at a computer, or after "Remove download" until "Keep Ask ready on this iPhone" is on again.

/// The network as the download sees it.
enum AskNetwork: Equatable, Sendable {
    case unknown
    case offline
    /// Wi-Fi or wired, not in Low Data Mode.
    case wifi
    /// Wi-Fi in Low Data Mode.
    case lowData
    /// Mobile data only, or a hotspot.
    case mobileOnly
}

/// What the keeper does next.
enum AskReadyStep: Equatable, Sendable {
    /// Nothing: no household yet, Ask points elsewhere, the person switched it off, or the phone can't run a model.
    case nothing
    /// Start (or resume) the download.
    case download
    /// Wait, and say why.
    case wait(AskReadyWait)
    /// The file is here and Ask uses nothing yet: use it.
    case use
}

/// Why it's waiting.
enum AskReadyWait: Equatable, Sendable {
    case forWiFi
    case lowDataMode
    /// Free this much more.
    case room(Int64)
    /// Under way, or being checked.
    case working
}

enum AskReady {
    /// Kept on this device: "Keep Ask ready", on by default for compact models (<= 4 GB) and opt-in for large desktop models.
    nonisolated static let keepKey = "ask.keepReady"
    /// Models above 4 GB (e.g., 9B/27B Mac defaults) wait for one click before starting a multi-gigabyte download.
    nonisolated static let autoDownloadLimitBytes: Int64 = 4_000_000_000

    static func defaultKeep(for modelBytes: Int64) -> Bool {
        modelBytes <= autoDownloadLimitBytes
    }

    @MainActor
    static var keep: Bool {
        get {
            if let stored = UserDefaults.standard.object(forKey: keepKey) as? Bool {
                return stored
            }
            return defaultKeep(for: ModelDownloader.chosen.bytes)
        }
        set { UserDefaults.standard.set(newValue, forKey: keepKey) }
    }

    /// The decision, from what's known; pure, so it can be tested.
    static func next(hasHousehold: Bool, keep: Bool, chosen: AskModelChoice?, fits: Bool, file: String, state: DownloadState,
                     network: AskNetwork, free: Int64?, needed: Int64) -> AskReadyStep {
        guard hasHousehold, fits else { return .nothing }
        switch chosen {
        case .address?: return .nothing
        case .onDevice(let f, _)? where f == file && state == .ready: return .nothing
        default: break
        }
        if state == .ready { return chosen == nil || chosen?.isOnDevice == true ? .use : .nothing }
        guard keep else { return .nothing }
        switch state {
        case .downloading, .checking: return .wait(.working)
        default: break
        }
        switch network {
        case .wifi: break
        case .lowData: return .wait(.lowDataMode)
        case .unknown, .offline, .mobileOnly: return .wait(.forWiFi)
        }
        if let free, free < needed { return .wait(.room(needed - free)) }
        return .download
    }
}

/// Runs the decision when something that can change it happens, never on a timer: at launch, when the household
/// appears, when the app comes to the front, when the network or the download changes (a finish, a failure, a break;
/// not progress), and when "Keep Ask ready" is switched on. Its looks are made off the main thread (the setting is
/// read from the core; free space is measured only when a download is about to start). It stops once the model is in
/// place. Loading the model afterwards waits for a moment with no touch on the screen, never mid-gesture.
@MainActor
@Observable
final class AskReadyKeeper {
    static let shared = AskReadyKeeper()
    /// Says the model Ask uses changed (it was set here), for the Ask tab to read it again.
    private(set) var changed = 0
    /// What it's waiting for, for the Ask tab's quiet line.
    private(set) var waiting: AskReadyWait?
    @ObservationIgnored private var store: HomeStore?
    @ObservationIgnored private var front: NSObjectProtocol?
    @ObservationIgnored private var looking: Task<Void, Never>?
    @ObservationIgnored private var again = false
    /// Done: the model is in place; nothing more to watch.
    @ObservationIgnored private(set) var done = false

    /// Starts keeping Ask ready. Called at launch; and again when "Keep Ask ready" is switched on.
    func accessChanged(_ store: HomeStore) {
        HubAskChat.shared.pause()
        let access = store.accessGeneration
        Task {
            guard access == store.accessGeneration else { return }
            _ = try? await store.read { try await $0.askPause() }
            guard access == store.accessGeneration else { return }
            try? await store.read { try await $0.askWarmStop() }
            guard access == store.accessGeneration else { return }
            if store.status?.state == .member, store.status?.onFamilyScreen != true {
                start(store)
            } else {
                waiting = nil
                finish()
                try? await store.read { try await $0.askReleaseModel() }
            }
        }
    }

    func start(_ store: HomeStore) {
        self.store = store
        done = false
        if front == nil {
            front = NotificationCenter.default.addObserver(forName: PlatformApp.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
                self?.soon()
            }
        }
        ModelDownloader.shared.changed = { [weak self] in self?.soon() }
        watchHousehold(store)
        look()
    }

    /// The household appearing (setup made or joined it) is one of the events.
    private func watchHousehold(_ store: HomeStore) {
        guard store.household == nil else { return }
        withObservationTracking { _ = store.household } onChange: { [weak self] in
            Task { @MainActor in
                guard let self, !self.done else { return }
                self.look()
                self.watchHousehold(store)
            }
        }
    }

    /// An event's look, once the run loop is in its default mode: never while a finger is scrolling.
    nonisolated private func soon() {
        RunLoop.main.perform(inModes: [.default]) { [weak self] in
            MainActor.assumeIsolated { self?.look() }
        }
    }

    /// One look, unless one is under way (then one more after it).
    func look() {
        guard !done, let store else { return }
        if looking != nil { again = true; return }
        looking = Task { [weak self] in
            await self?.decide(store)
            guard let self else { return }
            self.looking = nil
            if self.again { self.again = false; self.look() }
        }
    }

    /// Where things stand, and the step that follows.
    private func decide(_ store: HomeStore) async {
        // Shared Family Screens never offer Ask; skip downloading the 530 MB on-device model.
        if store.status?.role == "shared" || store.status?.familyScreen == true {
            waiting = nil
            finish()
            return
        }
        let access = store.accessGeneration
        let downloader = ModelDownloader.shared
        let chosen: AskModelChoice?
        do { chosen = try await store.read { try await $0.askModel() } }
        catch { return }
        let inputs = (household: store.household != nil, file: downloader.model.file, state: downloader.state,
                      network: downloader.network, needed: downloader.model.bytes + ModelDownloader.spareBytes)
        let decide = { (free: Int64?) in
            AskReady.next(hasHousehold: inputs.household, keep: AskReady.keep, chosen: chosen, fits: !SmallModel.fitting().isEmpty,
                          file: inputs.file, state: inputs.state, network: inputs.network, free: free, needed: inputs.needed)
        }
        var step = await Task.detached { decide(nil) }.value
        // Free space only now, about to start: measured off the main thread.
        if step == .download {
            step = await Task.detached { decide(ModelDownloader.freeSpace()) }.value
        }
        guard access == store.accessGeneration, inputs.file == downloader.model.file,
              !Task.isCancelled else { return }
        if case .wait(let w) = step { waiting = w } else { waiting = nil }
        switch step {
        case .download:
            downloader.start()
        case .use:
            do {
                _ = try await AskModelActions.use(downloader.model, replacing: chosen, downloader: downloader, store: store)
            } catch { return }
            guard access == store.accessGeneration else { return }
            changed += 1
            finish()
            loadWhenStill(store)
        case .nothing:
            // In place: nothing more to do until the person changes something in Ask uses.
            if case .onDevice(let f, _)? = chosen, f == inputs.file, inputs.state == .ready { finish() }
        case .wait:
            break
        }
    }

    private func finish() {
        done = true
        ModelDownloader.shared.changed = nil
    }

    /// Loads the model once nothing has been touched for a few seconds: a timer in the run loop's default mode, which
    /// doesn't fire while a finger is scrolling, so a gesture never meets the load.
    private func loadWhenStill(_ store: HomeStore) {
        let access = store.accessGeneration
        let timer = Timer(timeInterval: 3, repeats: false) { _ in
            Task { @MainActor in
                guard PlatformApp.isActive, access == store.accessGeneration else { return }
                _ = try? await store.read { [today = store.today] in try await $0.askWarm(today: today, modelsFolder: ModelDownloader.folder) }
            }
        }
        RunLoop.main.add(timer, forMode: .default)
    }
}
