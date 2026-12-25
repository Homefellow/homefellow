import Foundation
import Observation
import SwiftUI
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

// The one object every screen asks. It runs every core call off the main thread, one at a time (through the
// `Core`), never blocks a screen, keeps in step with the other phones, and publishes what changed after each save
// and each round of keeping in step, so Today refreshes when Jo's change arrives. A refusal comes back as a typed
// `CoreRefusal` with docs/app.md's words.

/// A status reply can be retried on the same open store. It is never a reason to erase a copy.
enum OpeningFailure: Error, Equatable, Sendable {
    case update, keys, status, storage, damaged, incomplete

    init(_ error: Error) {
        if let problem = error as? Self {
            self = problem
            return
        }
        guard case let OpenError.Failed(code, _) = error else {
            self = .storage
            return
        }
        switch RefusalCode(word: code) {
        case .schemaTooNew, .rulesVersionLower: self = .update
        case .keys: self = .keys
        case .damagedKeys, .damagedStore: self = .damaged
        default: self = .storage
        }
    }

    var offersReset: Bool { self == .damaged || self == .incomplete }

    func words(device: String) -> (heading: String, line: String) {
        switch self {
        case .update:
            return ("Update Homefellow to open your home.", "Your home was saved here by a newer version of Homefellow. Install the latest update to open it.")
        case .keys:
            return ("Unlock your \(device) to open your home.", "Homefellow couldn't read this device's Keychain yet. Unlock your device and try again.")
        case .status:
            return ("Homefellow couldn't check this \(device).", "Try again to open your home. Everything saved here stays on this \(device).")
        case .storage:
            return ("Homefellow couldn't open your home.", "Try again when this device’s storage is available. Your local copy stays here.")
        case .damaged:
            return ("Homefellow couldn't open your home.", "Try opening it again. If this keeps happening, you can reset this device's local copy and rejoin your household.")
        case .incomplete:
            return ("The reset didn’t finish.", "Finish removing the old local copy before opening a new one.")
        }
    }
}

/// Where this phone stands, for the frame to pick its place.
enum Phase: Equatable, Sendable {
    /// Opening the household; the launch screen's night stays up.
    case opening
    /// No household yet: setup's first screen, with its two ways in.
    case notSetUp
    /// It belongs: Today, Home and Ask.
    case member
    /// Recovering with the 24 words, not yet checked; or refused ("These words don't open a household").
    case recovering(refused: Bool)
    /// A phone restored from a backup: "This iPhone was restored from a backup."
    case needsInvite
    /// "This iPhone was removed from the Riveras."
    case removed
    /// The household couldn't be opened at all.
    case failed(OpeningFailure)
}

extension Phase {
    /// Recovering, refused or not.
    var isRecovering: Bool { if case .recovering = self { true } else { false } }
}

/// How keeping in step stands, in docs/app.md's words (section 21). Never an alarm.
enum Connection: Equatable, Sendable {
    case upToDate
    /// "Catching up…", once bringing in what's new has taken more than two seconds.
    case catchingUp
    /// "Not connected. Your changes will go out when you're back.", once a change hasn't gone out for 30 s.
    case notConnected

    /// The words a screen shows for it; nil when there's nothing to say.
    var words: String? {
        switch self {
        case .upToDate: nil
        case .catchingUp: "Catching up…"
        case .notConnected: "Not connected. Your changes will go out when you're back."
        }
    }
}

/// Non-destructive advisory sync states reported by the mailbox or version skew.
enum SyncAdvisory: Equatable, Sendable {
    case upgradeRequired(minVersion: String?)
    case maintenance(retryAfterSeconds: Int?)
    /// Strictly advisory: an untrusted mailbox never causes a device to delete local data.
    case householdGone
}

@MainActor
@Observable
final class HomeStore {
    // MARK: What screens read

    /// Where this phone stands.
    private(set) var phase: Phase = .opening
    /// How keeping in step stands.
    private(set) var connection: Connection = .upToDate
    /// When a round last reached the mailbox and was answered, kept across launches: About's "Last caught up"
    ///. Added for the iPhone; nothing else reads it.
    private(set) var lastCaughtUp: Date? = UserDefaults.standard.object(forKey: "store.lastCaughtUp") as? Date
    /// Advisory sync notice (upgrade required, maintenance pause, or household gone). Never wipes local data.
    private(set) var syncAdvisory: SyncAdvisory?
    /// Calm non-blocking banner text when newer changes are held or the mailbox requests an update/pause.
    var versionSkewNotice: String? {
        switch syncAdvisory {
        case .upgradeRequired(let minVersion):
            if let v = minVersion, !v.isEmpty {
                return "Update Homefellow to version \(v) or newer to keep your home up to date."
            }
            return "Update Homefellow to keep your home up to date."
        case .maintenance:
            return "Keeping up to date is paused for a little while. Your changes stay safe here."
        case .householdGone:
            return "This home can no longer be kept up to date. Everything already here stays readable."
        case nil:
            return (status?.held ?? 0) > 0 ? "Update Homefellow to see newer changes." : nil
        }
    }
    /// Lifetime of UI work, separate from changes to the household's content.
    private(set) var accessGeneration = 0
    @ObservationIgnored private var refreshVersion = 0
    @ObservationIgnored private var refreshing: Task<Void, Never>?
    @ObservationIgnored var accessDidChange: (() -> Void)?
    /// Resolve the current router after a merge. The previous router can already be retired.
    @ObservationIgnored var showMergeUndo: ((String, @escaping @MainActor () async -> Void) -> Void)?

    private(set) var status: DeviceStatus? {
        didSet {
            guard let oldValue, !oldValue.sameAccess(as: status) else { return }
            accessGeneration &+= 1
            listDrafts.removeAll()
            household = nil
            lists = .empty
            hasHomeLists = false
            todayTodos = []
            lastDevices.removeAll()
            screenHubs.removeAll()
            hub = nil
            householdReviews = HouseholdReviews()
            calendars.accessChanged()
            sameCalendarQuestion = nil
            joinedNotice = nil
            toldKeySync = false
            photoCache.removeAllObjects()
            thumbnailCache.removeAllObjects()
            photosVersion &+= 1
            // Setup keeps its own flow while the draft becomes a household.
            if oldValue.state == .member || oldValue.state == .removed {
                isReadOnly = false
                reminders.accessChanged()
                accessDidChange?()
            }
        }
    }

    /// An unlock belongs to the person and screen that requested it. A read
    /// started after the prompt would otherwise use the next person's access.
    func unlockForCurrentAccess(_ unlock: @MainActor () async -> Bool) async -> Bool {
        let owner = accessGeneration
        guard status?.state == .member, !Task.isCancelled, await unlock() else { return false }
        return owner == accessGeneration && !Task.isCancelled
    }

    func checkAccess(_ generation: Int) throws {
        guard generation == accessGeneration else { throw CancellationError() }
    }

    // Personal quick entries live in memory for this membership. A shared screen never reads these.
    @ObservationIgnored private var listDrafts: [RowID: ListEntryDraft] = [:]

    func listDraft(_ list: RowID) -> ListEntryDraft {
        if let existing = listDrafts[list] { return existing }
        let entry = ListEntryDraft(list: list)
        listDrafts[list] = entry
        return entry
    }
    @ObservationIgnored private var toldKeySync = false
    /// The household's row.
    private(set) var household: Household?
    /// Home's lists.
    private(set) var lists: HomeLists = .empty
    private(set) var hasHomeLists = false
    private(set) var householdReviews = HouseholdReviews()
    /// Today's to-dos for this phone's person: showing or overdue, theirs or nobody's.
    private(set) var todayTodos: [DueTodo] = []
    /// Bumped after every save and every round of keeping in step that brought something: screens re-read with
    /// `.task(id: store.revision)`.
    private(set) var revision = 0
    /// Setup is under way on this phone: it began here (starting, joining or recovering) and hasn't said it's
    /// finished. The frame keeps setup showing while this is true, even once the household exists, and after the
    /// app is closed and opened again. Setup ends it with `finishSetup()`.
    private(set) var setupUnderway = false
    // An in-memory household has its own setup. It cannot resume or replace the device's real draft.
    private let setupDefaults: UserDefaults
    var backupHistory: Backups.History? {
        guard !isPreview || setupDefaults !== UserDefaults.standard else { return nil }
        return Backups.History(status: status, defaults: setupDefaults)
    }
    private var previewSetupStep: String?
    /// Where setup is, as setup itself names its steps ("calendars", "invite", "recovery"): kept across a
    /// closed app so setup comes back where it was. Only the Setup area reads and writes it.
    var setupStep: String? {
        get { isPreview ? previewSetupStep : setupDefaults.string(forKey: "setup.step") }
        set {
            if isPreview { previewSetupStep = newValue }
            else { setupDefaults.set(newValue, forKey: "setup.step") }
        }
    }
    /// Bumped when photos arrive from the other phones, so pictures waiting for one look again.
    private(set) var photosVersion = 0
    /// The household's always-on home hub, as this device reaches it (Core/HubLibrary.swift); nil in a household
    /// with none, where nothing about a hub shows anywhere.
    private(set) var hub: HubPlace?
    /// The household's devices as last read, for finding its hub again when an address changes here.
    @ObservationIgnored private var lastDevices: [DeviceInfo] = []
    @ObservationIgnored private var screenHubs: [String] = []
    /// The household calendar this phone's calendar looks like, waiting for "Is this the same calendar?".
    var sameCalendarQuestion: SameCalendarQuestion?

    /// The phone's calendars (EventKit).
    let calendars: PhoneCalendars
    /// The phone's reminders (notifications).
    let reminders: Reminders
    /// Only visible when the last installation could not be confirmed.
    var reminderWarning: String?
    /// "Jo's iPhone joined the Riveras.", after keeping in step.
    let joinedNotices: JoinedNotices
    /// A phone that just joined, said while the app is in front (the frame shows it as its note).
    var joinedNotice: String?
    /// The core, for `read` and `change`.
    private(set) var core: Core
    /// True for the preview double (and while the household couldn't be opened): nothing reaches a mailbox.
    private(set) var isPreview: Bool

    /// The household's zone (the phone's until the household has one).
    var zone: TimeZone { household?.zone ?? .current }
    var deviceApps: DeviceApps {
        DeviceApps(household, wall: photosOnlyFrames, adult: status?.adult == true, readOnly: cannotChange)
    }
    /// All entry points recheck the current grant, even if a sheet outlives a sync.
    func changeApp(_ app: BuiltInApp, enabled: Bool) async throws {
        let available = deviceApps
        guard available.canManage, available.settings.contains(app) else {
            throw CoreRefusal(code: .notThere, message: "This app is unavailable.", mailboxSaid: nil, looksLike: nil)
        }
        _ = try await change { try await $0.setHouseholdApp(app, enabled: enabled) }
    }

    var listsEnabled: Bool { deviceApps.active.contains(.lists) }
    var choresEnabled: Bool { deviceApps.active.contains(.chores) }
    var contactsEnabled: Bool { deviceApps.active.contains(.contacts) }
    var showsContacts: Bool { contactsEnabled }
    var photosEnabled: Bool { deviceApps.active.contains(.photos) || deviceApps.frames }
    var showsPhotos: Bool { deviceApps.active.contains(.photos) }
    /// A family screen or the household's shared device: frames only, read only.
    var photosOnlyFrames: Bool { status?.onFamilyScreen == true }
    /// This device picks photos and likes them: a person's phone, a child's included.
    var canPickPhotos: Bool { showsPhotos && !cannotChange && !photosOnlyFrames }
    /// This device makes, changes and removes collections and takes photos out: a grown-up's phone.
    var canManagePhotos: Bool { canPickPhotos && !isChildsDevice }
    /// Today, in the household's zone.
    var today: Day { Day.today(in: zone) }
    /// This phone's person.
    var me: RowID? { status?.person }
    /// A child may make ordinary changes, but cannot use grown-up controls.
    var isChildsDevice: Bool { status?.role == "child" || status?.adult == false }
    /// Looking through a removed phone's household ("See what's here"): read only, the core refusing any save.
    var isReadOnly = false
    /// Nothing can be changed here: a child's device, or a removed phone being looked through. Screens hide `+`
    /// and every changing control for it.
    /// Only a removed phone looking at what it still holds. A child's device changes things like any other; what
    /// it can't do (invite, remove a phone, the recovery code) is hidden where those are offered.
    var cannotChange: Bool { isReadOnly }
    /// Everyone who lives here, then the animals: for faces in rows.
    var everyone: [EntitySummary] { lists.people + lists.animals + lists.vehicles + lists.appliances + lists.providers }

    /// Someone or something by id, for their name and picture in a row.
    func entity(_ id: RowID?) -> EntitySummary? {
        guard let id else { return nil }
        return everyone.first { $0.id == id }
    }

    // MARK: Opening

    init(runner: CoreRunner, preview: Bool = false, setupDefaults: UserDefaults = .standard) {
        self.setupDefaults = setupDefaults
        setupUnderway = !preview && setupDefaults.bool(forKey: "setup.underway")
        core = Core(runner: runner)
        isPreview = preview
        calendars = PhoneCalendars(preview: preview)
        reminders = Reminders(preview: preview)
        joinedNotices = JoinedNotices(preview: preview)
        calendars.store = self
        reminders.store = self
        if !preview { followTheApp() }
        #if DEBUG && canImport(UIKit)
        if !preview { CalendarChangeForWalks.seedIfAsked(); CalendarChangeForWalks.scheduleIfAsked(calendars); NearProof.runIfAsked(); NearProof.photoIfAsked(self); NearProof.backupIfAsked(self); NearProof.twinIfAsked(self) }
        #endif
    }

    @ObservationIgnored private var opening: Task<Void, Never>?
    @ObservationIgnored private var resetting = false

    /// The first interaction can draw the launch screen while the Keychain
    /// and both SQLite sessions open. All consumers join the same attempt.
    static func open() -> HomeStore {
        let store = HomeStore(runner: ClosedRunner())
        store.beginOpen()
        return store
    }

    private func beginOpen() {
        guard opening == nil, !resetting else { return }
        phase = .opening
        opening = Task { @MainActor [weak self] in
            let result = await Task.detached(priority: .userInitiated) { () -> Result<RustRunner, OpeningFailure> in
                do { return .success(try RustRunner()) }
                catch { return .failure(OpeningFailure(error)) }
            }.value
            guard let self else { return }
            opening = nil
            switch result {
            case .success(let live):
                core = Core(runner: live)
                setupUnderway = setupDefaults.bool(forKey: "setup.underway")
            case .failure(let problem):
                phase = .failed(problem)
            }
        }
    }

    /// A status or Keychain read on an existing handle retries on that
    /// handle. Only failed construction starts another open.
    func reopenIfFailed() async {
        guard case .failed = phase, !resetting else { return }
        if core.runner is ClosedRunner { beginOpen() }
        else { phase = .opening }
        await refresh()
        await syncNow()
    }

    /// Recheck the same failure. An unlock, storage repair or successful
    /// foreground retry invalidates the confirmation.
    func resetLocalHouseholdAfterFailure(_ reason: OpeningFailure) async {
        guard reason.offersReset, phase == .failed(reason), core.runner is ClosedRunner, !isPreview else { return }
        await reopenIfFailed()
        guard phase == .failed(reason), core.runner is ClosedRunner else { return }
        _ = await replaceLocalCopy()
    }

    /// Explicit Mac testing action and the disposable debug launch. A
    /// confirmation for a retired presentation cannot remove a new copy.
    func resetOpenCopy(access: Int) async -> Bool {
        guard !isPreview, !resetting, access == accessGeneration, status != nil, core.runner is RustRunner else { return false }
        if case .failed = phase { return false }
        return await replaceLocalCopy()
    }

    private func replaceLocalCopy() async -> Bool {
        guard !resetting, opening == nil else { return false }
        resetting = true
        let live = core.runner as? RustRunner
        core = Core(runner: ClosedRunner())
        phase = .opening
        refreshVersion &+= 1
        refreshing?.cancel()
        refreshing = nil
        coalesceSyncTask?.cancel()
        retry?.cancel()
        syncAgain = false
        mailboxWatch?.reset()
        mailboxWatch = nil
        watchConnected = false
        watchUnsupported = false
        if status != nil { status = nil }
        else {
            accessGeneration &+= 1
            listDrafts.removeAll()
            reminders.accessChanged()
            accessDidChange?()
        }
        await Waking.shared.unregister()
        await live?.close()
        if syncing { await withCheckedContinuation { roundWaiters.append($0) } }
        do {
            try await Task.detached(priority: .userInitiated) {
                try AppStorage.localCopy().reset()
            }.value
        } catch {
            // Inspect the durable marker on retry. Never claim a clean
            // replacement after an incomplete removal.
            resetting = false
            beginOpen()
            await refresh()
            return false
        }
        setupUnderway = false
        household = nil
        lists = .empty
        hasHomeLists = false
        todayTodos = []
        lastCaughtUp = nil
        toldKeySync = false
        syncAdvisory = nil
        connection = .upToDate
        resetting = false
        revision += 1
        beginOpen()
        await refresh()
        return phase == .notSetUp
    }

    /// The preview double with the Riveras (or, `empty`, no household yet), for Xcode previews.
    static func preview(empty: Bool = false) -> HomeStore {
        let store = HomeStore(runner: PreviewRunner(empty: empty), preview: true)
        Task { await store.refresh() }
        return store
    }

    /// Reads where this phone stands and what Today and Home show. Called on launch and after every change.
    func refresh() async {
        await opening?.value
        guard !resetting else { return }
        if case .failed = phase { return }
        refreshVersion &+= 1
        let version = refreshVersion
        refreshing = Task {
            await readHome(version: version)
            if version == refreshVersion { refreshing = nil }
        }
        // Launch, a foreground round and a save can overlap. Only the latest read can publish,
        // and every caller (including the one routing an invite) needs its result before continuing.
        while let refreshing { await refreshing.value }
    }

    private func readHome(version: Int) async {
        guard version == refreshVersion else { return }
        do {
            // Each value is set only when it changed: a round that brings nothing redraws nothing.
            let s: DeviceStatus
            do {
                s = try await core.status()
            } catch {
                guard version == refreshVersion else { return }
                // Drop the previous person's screen before offering a retry.
                status = nil
                let locked = (error as? CoreRefusal)?.code == .keys && phase == .opening
                showPhase(.failed(locked ? .keys : .status))
                return
            }
            guard version == refreshVersion else { return }
            if status != s { status = s }
            // Report whether `recovery_key` is actually stored in the synchronizable Keychain partition
            // (not `ubiquityIdentityToken`, which is nil whenever the iCloud Documents container isn't entitled).
            if s.state == .member, !isPreview, !s.onFamilyScreen, !toldKeySync {
                toldKeySync = true
                let access = accessGeneration
                Task.detached(priority: .utility) { [weak self] in
                    let follows = (try? KeychainStore().follows(name: "recovery_key")) == true
                    guard let self, await self.accessGeneration == access else { return }
                    _ = try? await self.read { try await $0.setKeySync(on: follows) }
                }
            }
            // A sync can complete a partial export. Recheck the provider's
            // pending delivery as well as the core's refresh request.
            if !isPreview && !s.onFamilyScreen {
                if s.backupWanted == true {
                    Task { await Backups.writeIfWanted(self) }
                } else if s.unsent == 0 && backupHistory?.needsDelivery == true {
                    Task { await Backups.backUpIfDue(self) }
                }
            }
            let next: Phase
            switch s.state {
            case .notSetUp: next = .notSetUp
            case .needsInvite: next = .needsInvite
            case .removed: next = .removed
            case .recovering: next = .recovering(refused: phase == .recovering(refused: true))
            case .member: next = .member
            }
            // Close a personal surface immediately. Open one only once the name for incoming links
            // has landed, or the device has tried to read it and needs the generic wording.
            if next != .member { showPhase(next) }
            guard s.state != .notSetUp else { return }
            let h = try? await core.household()
            guard version == refreshVersion else { return }
            if let h, household != h { household = h }
            if next == .member { showPhase(next) }
            guard h != nil else { return }
            let l = try await core.homeLists()
            guard version == refreshVersion else { return }
            if lists != l { lists = l }
            if !hasHomeLists { hasHomeLists = true }
            // The household's home hub, if it has one: Settings and Photos show it only then.
            if s.onFamilyScreen {
                let hubs = (try? await core.deviceSettings())?.hubDevices ?? []
                guard version == refreshVersion else { return }
                lastDevices.removeAll()
                screenHubs = hubs
            } else {
                let devices = try? await core.devices()
                guard version == refreshVersion else { return }
                screenHubs.removeAll()
                if let devices { lastDevices = devices }
            }
            refreshHub()
            if s.person != nil && !s.onFamilyScreen {
                let t = try await core.today(today)
                guard version == refreshVersion else { return }
                if todayTodos != t { todayTodos = t }
            }
            #if DEBUG
            #if os(macOS)
            // A launch that requests a fresh fixture must never report the
            // old household's name or readiness while checking the reset.
            guard !demoResetPending else { return }
            #endif
            if phase == .member, !emittedDemoReady {
                emittedDemoReady = true
                DemoEvents.emit("app_ready", detail: [
                    "preview": isPreview,
                    "household": household?.name ?? "",
                    "revision": revision,
                ])
            }
            #endif
        } catch {
            // What was last shown stays on screen; the next refresh tries again.
        }
    }

    private func showPhase(_ next: Phase) {
        if phase != next {
            if next == .removed {
                Task { await Waking.shared.unregister() }
            }
            if next == .notSetUp || next == .removed {
                mailboxWatch?.reset()
            }
            phase = next
            syncWatchLifecycle()
        }
    }

    /// Finds the household's home hub among its devices, with the address kept on this device.
    private func refreshHub() {
        let h = status?.onFamilyScreen == true
            ? HubPlace.choose(screenHubs: screenHubs) { HubAddress.stored(for: $0) }
            : HubPlace.choose(lastDevices) { HubAddress.stored(for: $0) }
        if hub != h { hub = h }
    }

    /// Keeps where this device finds a home hub on the home network (blank forgets it), on this device only.
    @discardableResult
    func setHubAddress(_ text: String, for device: String) -> String? {
        let kept = HubAddress.store(text, for: device)
        refreshHub()
        return kept
    }

    // MARK: Asking the core

    // MARK: Setup

    /// Setup has begun on this phone (called by the store itself when a household is started, joined or recovered
    /// here; setup may call it too, as it starts).
    func beginSetup() {
        setupUnderway = true
        if !isPreview { setupDefaults.set(true, forKey: "setup.underway") }
    }

    /// Setup is finished: its last step is done, or the person left it. The frame moves to Today.
    func finishSetup() {
        setupUnderway = false
        setupStep = nil
        if !isPreview { setupDefaults.set(false, forKey: "setup.underway") }
    }

    /// A read: runs off the main thread, against this phone's own database. Reads run alongside a change or a
    /// round of keeping in step, and never wait on the network.
    func read<T: Sendable>(_ call: @Sendable (Core) async throws -> T) async throws -> T {
        await opening?.value
        guard !resetting else { throw CancellationError() }
        if case .failed = phase { throw CancellationError() }
        let access = accessGeneration
        let scoped = Core(runner: core.runner, accessRevision: status?.accessRevision)
        do {
            let result = try await call(scoped)
            try checkAccess(access)
            return result
        } catch {
            try checkAccess(access)
            throw error
        }
    }

    /// A change: saved on this phone first, then Today and Home are read again, `revision` moves on, the
    /// reminders are planned again, and what's new goes out to the other phones. Throws a `CoreRefusal`.
    @discardableResult
    func change<T: Sendable>(_ call: @Sendable (Core) async throws -> T) async throws -> T {
        try await change(afterSave: {}, call)
    }

    /// A short visual confirmation can finish between the local save and replacing the visible rows.
    @discardableResult
    func change<T: Sendable>(afterSave: () async -> Void, _ call: @Sendable (Core) async throws -> T) async throws -> T {
        let before = phase
        let access = accessGeneration
        let (result, current) = try await commit(afterSave: afterSave, call)
        guard current, before != .member || access == accessGeneration else { throw CancellationError() }
        noticeSetupBegan(from: before)
        return result
    }

    private func commit<T: Sendable>(afterSave: () async -> Void, _ call: @Sendable (Core) async throws -> T) async throws -> (T, Bool) {
        await opening?.value
        guard !resetting else { throw CancellationError() }
        if case .failed = phase { throw CancellationError() }
        let access = accessGeneration
        let result: T
        do {
            let scoped = Core(runner: core.runner, accessRevision: status?.accessRevision)
            result = try await call(scoped)
        } catch let refusal as CoreRefusal where [.deviceRemoved, .deviceNeedsInvite, .recordChanged].contains(refusal.code) {
            // Reconcile the local screen with the copy that refused the request.
            await refresh()
            throw refusal
        }
        // Keep any committed work in the sync queue, but never run an old
        // editor's confirmation or deliver its result to the new surface.
        if access == accessGeneration { await afterSave() }
        let current = access == accessGeneration
        await afterChange()
        return (result, current)
    }

    /// When a person merges their own duplicate, the device now points to the
    /// surviving page. Retire every old action as usual. Only the receipt
    /// created for this exact new access can supply a fresh Undo.
    func mergePeople(_ from: RowID, into: RowID, message: String,
                     afterUndo: @escaping @MainActor () -> Void = {}) async throws {
        guard let before = status, phase == .member else { throw CancellationError() }
        let access = accessGeneration
        let (receipt, current) = try await commit(afterSave: {}) { try await $0.mergePeople(from, into: into) }
        if before.person == from {
            guard accessGeneration == access &+ 1, phase == .member,
                  let now = status, !now.onFamilyScreen, now.adult == true,
                  now.device == before.device, now.household == before.household, now.person == into,
                  let revision = receipt.mergedAccess, revision == now.accessRevision,
                  revision != before.accessRevision else { throw CancellationError() }
        } else {
            guard current, access == accessGeneration else { throw CancellationError() }
        }
        let owner = accessGeneration
        showMergeUndo?(message) { [weak self] in
            guard let self, self.accessGeneration == owner else { return }
            try? await self.change(afterSave: { afterUndo() }) { try await $0.undo(receipt.entry) }
        }
    }

    /// Takes back a change (the note's Undo).
    func undo(_ entry: EntryID?) async {
        guard let entry else { return }
        try? await change { try await $0.undo(entry) }
    }

    /// A household that came to be on this phone just now (started, joined, recovered): setup carries on.
    private func noticeSetupBegan(from before: Phase) {
        let wasOutside = before == .notSetUp || before == .needsInvite || { if case .recovering = before { return true } else { return false } }()
        if wasOutside, phase == .member {
            // A fresh household on this device starts with no calendars switched on (never stale keys from a wiped one).
            if before == .notSetUp {
                calendars.switchedOn = []
                calendars.alreadyHereKeys = []
            }
            beginSetup()
        }
    }

    /// Something changed outside a `change` call (a calendar read in): publish it as a change.
    func noteChanged() async { await afterChange() }

    private func afterChange() async {
        await refresh()
        revision += 1
        #if DEBUG
        DemoEvents.emit("data_changed", detail: ["revision": revision, "unsent": status?.unsent ?? 0])
        #endif
        if (status?.unsent ?? 0) > 0, firstUnsentAt == nil { firstUnsentAt = .now }
        await reminders.replan()
        syncAfterSave()
    }

    // MARK: Keeping in step

    #if DEBUG
    @ObservationIgnored private var emittedDemoReady = false
    #if os(macOS)
    @ObservationIgnored var demoResetPending = UserDefaults.standard.bool(forKey: "HFResetHousehold")
    #endif
    #endif
    private var syncing = false
    private var syncAgain = false
    private var firstUnsentAt: Date?
    @ObservationIgnored private var burstSyncUntil: Date?
    @ObservationIgnored private var coalesceSyncTask: Task<Void, Never>?

    /// Leading-edge save coalescing: sends the first edit immediately (0 ms delay for <200 ms UX), and coalesces
    /// rapid follow-up taps within a 2 s burst into one trailing sync 1.5 s later.
    private func syncAfterSave() {
        let inBurst = syncing || (burstSyncUntil.map { Date.now < $0 } ?? false)
        if !inBurst {
            coalesceSyncTask?.cancel()
            coalesceSyncTask = nil
            burstSyncUntil = Date.now.addingTimeInterval(2.0)
            syncSoon()
            return
        }
        burstSyncUntil = Date.now.addingTimeInterval(2.0)
        coalesceSyncTask?.cancel()
        coalesceSyncTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .milliseconds(1500))
            guard !Task.isCancelled, let self else { return }
            self.coalesceSyncTask = nil
            await self.syncNow()
        }
    }

    /// Flushes any coalesced trailing save immediately (e.g., when entering the background).
    private func flushCoalescedSync() {
        guard coalesceSyncTask != nil else { return }
        coalesceSyncTask?.cancel()
        coalesceSyncTask = nil
        syncSoon()
    }

    /// Keeps in step now (on launch, coming to the front, pull to refresh), or as soon as the round under way ends.
    func syncSoon() {
        Task { await syncNow() }
    }

    /// One or more rounds of sending and collecting, then the files, the calendar's writes and the reminders.
    func syncNow() async {
        coalesceSyncTask?.cancel()
        coalesceSyncTask = nil
        guard phase == .member || phaseIsRecovering, !isPreview || keepsInStepInPreview else { return }
        if syncing {
            // A round is under way (it may have started before what's wanted now): one more after it, and wait for
            // both, so a pull-down shows what it brought before its spinner goes.
            syncAgain = true
            await withCheckedContinuation { roundWaiters.append($0) }
            return
        }
        syncing = true
        defer {
            syncing = false
            let waiting = roundWaiters
            roundWaiters = []
            waiting.forEach { $0.resume() }
        }
        repeat {
            syncAgain = false
            let started = Date.now
            // A slow round can end without a new connection state, for example on a lost reply.
            let previous = connection
            defer {
                if connection == .catchingUp { connection = previous }
            }
            // "Catching up…" only once it has taken more than two seconds.
            let slow = Task { @MainActor in
                try? await Task.sleep(for: .seconds(2))
                if !Task.isCancelled, self.syncing, self.connection != .catchingUp { self.connection = .catchingUp }
            }
            let report = try? await core.sync()
            slow.cancel()
            guard !resetting else { return }
            let brought = report?.brought ?? false
            lastRoundUnanswered = report == nil || report?.unanswered == true
            if let report, report.stopped == nil {
                lastCaughtUp = .now
                UserDefaults.standard.set(lastCaughtUp, forKey: "store.lastCaughtUp")
            }
            #if DEBUG
            NSLog("Homefellow round: sent %d received %d events %d stopped %@ took %.2fs", report?.sent.count ?? -1, report?.received.count ?? -1,
                  report?.events.count ?? -1, report?.stopped?.reason ?? "-", Date.now.timeIntervalSince(started))
            #endif
            await refresh()
            guard phase == .member || phaseIsRecovering else { return }
            if report?.events.contains(where: { $0.type == "recovery_changed" }) == true { RecoveryMade.changed() }
            if brought {
                revision += 1
                await joinedNotices.check(self)
            }
            #if DEBUG
            DemoEvents.emit("sync_done", detail: [
                "sent": report?.sent.count ?? 0,
                "received": report?.received.count ?? 0,
                "brought": brought,
                "revision": revision,
            ])
            #endif
            if report?.mayTransferFiles == true, phase == .member {
                _ = try? await core.sendFiles()
                if let fetched = try? await core.fetchFiles(), !fetched.fetched.isEmpty {
                    revision += 1
                    photosVersion += 1
                }
            }
            guard !resetting else { return }
            await calendars.finishWrites()
            await reminders.replan()
            guard !resetting else { return }
            // A lost or unreadable reply must not clear an existing advisory.
            updateConnection(stopped: report == nil ? SyncStop(reason: "no_answer") : report?.stopped)
        } while syncAgain
    }

    private var phaseIsRecovering: Bool { if case .recovering = phase { true } else { false } }

    /// After a round of keeping in step: "Not connected" once a change hasn't gone out for 30 s, cleared as soon as
    /// the mailbox answers; and while anything is unsent, another try after a growing wait (2 s doubling to 5
    /// minutes), so a change goes out without waiting for the next save or the app coming forward.
    private func updateConnection(stopped: SyncStop?) {
        let reason = stopped?.reason
        let unsent = status?.unsent ?? 0
        if reason == "recovery_refused" { phase = .recovering(refused: true) }
        switch reason {
        case "upgrade_required":
            syncAdvisory = .upgradeRequired(minVersion: stopped?.minVersion)
        case "maintenance":
            syncAdvisory = .maintenance(retryAfterSeconds: stopped?.retryAfterSeconds)
        case "household_gone":
            syncAdvisory = .householdGone
        case nil, "more_to_do":
            syncAdvisory = nil
        default:
            break
        }
        let answered = reason == nil || reason == "more_to_do"
        if unsent == 0 { firstUnsentAt = nil }
        if reason == nil && unsent == 0 {
            if connection != .upToDate { connection = .upToDate }
            retry?.cancel()
            retryWait = nil
            return
        }
        if answered, connection != .upToDate { connection = .upToDate }
        if let first = firstUnsentAt, unsent > 0, !answered, Date.now.timeIntervalSince(first) >= 30 {
            if connection != .notConnected { connection = .notConnected }
        }
        if reason == "upgrade_required" || reason == "household_gone" {
            return
        }
        scheduleRetry(soon: reason == "more_to_do")
    }

    /// The wait before the next try, while something is unsent or more is waiting.
    private var retryWait: Duration?
    private var retry: Task<Void, Never>?

    private func scheduleRetry(soon: Bool) {
        let wait: Duration = soon ? .milliseconds(200) : min((retryWait ?? .seconds(1)) * 2, .seconds(300))
        if !soon { retryWait = wait }
        retry?.cancel()
        retry = Task { @MainActor [weak self] in
            try? await Task.sleep(for: wait)
            guard !Task.isCancelled else { return }
            await self?.syncNow()
        }
    }

    /// The network came back (the phone's own path monitor): try at once.
    func networkCameBack() {
        retryWait = nil
        mailboxWatch?.networkCameBack()
        syncSoon()
    }

    /// The app came to the front: catch up, and read the phone's calendars again.
    func cameToFront() async {
        await reopenIfFailed()
        await refresh()
        // Permission or the pending set can change even when we're offline.
        await reminders.replan()
        await calendars.readSwitchedOn()
        await syncNow()
        syncWatchLifecycle()
        keepInStep()
    }

    // MARK: Keeping in step while open

    /// The rounds while the app is open (Core/Phone/KeepingInStep.swift).
    private var keeping: Task<Void, Never>?
    private var roundWaiters: [CheckedContinuation<Void, Never>] = []
    /// The last round got no answer from the mailbox: the next waits longer.
    private var lastRoundUnanswered = false
    /// The wait between rounds while open; tests make it short.
    var keepInStepEvery: Duration = KeepInStepPace.every
    /// Tests only: the preview double keeps in step too, so the rounds can be counted.
    var keepsInStepInPreview = false
    /// Whether the app is in front; tests set it.
    var inFront: Bool = PlatformApp.isActive
    /// Live WebSocket watch state (`Core/Phone/MailboxWatch.swift`).
    private(set) var watchConnected = false
    private(set) var watchUnsupported = false
    private var screenActivity: KeepInStepPace.ScreenActivity = .awake
    @ObservationIgnored private var mailboxWatch: MailboxWatch?

    /// Called by Family Screen (`ScreenModel`) when switching between awake, resting, and night modes.
    func setScreenActivity(_ activity: KeepInStepPace.ScreenActivity) {
        guard screenActivity != activity else { return }
        screenActivity = activity
        if inFront && phase == .member {
            stopKeepingInStep()
            keepInStep()
        }
    }

    private func ensureMailboxWatch() -> MailboxWatch {
        if let existing = mailboxWatch { return existing }
        let watch = MailboxWatch(
            fetchAuth: { [weak self] in
                guard let self else { throw CancellationError() }
                return try await self.core.watchAuth()
            },
            onPoke: { [weak self] in self?.syncSoon() },
            onAuthFailure: { [weak self] in await self?.syncNow() },
            onStateChange: { [weak self] state in
                guard let self else { return }
                self.watchConnected = (state == .connected)
                self.watchUnsupported = (state == .unsupported)
                if self.keeping != nil {
                    self.stopKeepingInStep()
                    self.keepInStep()
                }
            }
        )
        mailboxWatch = watch
        return watch
    }

    /// Connects or disconnects live watch per platform lifecycle:
    /// - iOS / iPadOS: connected while in front and a member (including 24/7 Family Screens).
    /// - macOS: connected while a member even across window focus loss (macOS has no push wakes).
    private func syncWatchLifecycle() {
        guard !isPreview else { return }
        #if canImport(UIKit)
        let shouldConnect = inFront && phase == .member
        #else
        let shouldConnect = phase == .member
        #endif
        if shouldConnect {
            ensureMailboxWatch().start()
        } else {
            mailboxWatch?.stop()
        }
    }

    /// Starts the rounds while the app is in front and the phone belongs: safety-net cadence while live watch
    /// is connected, adaptive fallback otherwise, and zero polling during Family Screen night mode.
    func keepInStep() {
        guard keeping == nil else { return }
        guard let initial = KeepInStepPace.interval(
            base: keepInStepEvery,
            watchConnected: watchConnected,
            watchUnsupported: watchUnsupported,
            screen: screenActivity
        ) else { return }
        keeping = Task { @MainActor [weak self] in
            var wait = initial
            while !Task.isCancelled {
                try? await Task.sleep(for: wait)
                guard !Task.isCancelled, let self else { return }
                guard self.inFront, self.phase == .member else { continue }
                await self.syncNow()
                guard let nextBase = KeepInStepPace.interval(
                    base: self.keepInStepEvery,
                    watchConnected: self.watchConnected,
                    watchUnsupported: self.watchUnsupported,
                    screen: self.screenActivity
                ) else {
                    self.keeping = nil
                    return
                }
                wait = self.lastRoundUnanswered
                    ? min(wait * 2, max(KeepInStepPace.longest, nextBase))
                    : nextBase
            }
        }
    }

    /// Stops the rounds (the app went to the background).
    func stopKeepingInStep() {
        keeping?.cancel()
        keeping = nil
    }

    /// The store follows the app's own coming and going: rounds while in front, none behind.
    private func followTheApp() {
        let center = NotificationCenter.default
        center.addObserver(forName: PlatformApp.didEnterBackgroundNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.flushCoalescedSync()
                self?.inFront = false
                self?.stopKeepingInStep()
                #if canImport(UIKit)
                self?.syncWatchLifecycle()
                // As long as the system lets the app run behind, a calendar change is read and sent at once.
                self?.holdTimeBehind()
                #endif
            }
        }
        center.addObserver(forName: PlatformApp.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.inFront = true
                self?.syncWatchLifecycle()
                self?.keepInStep()
                #if canImport(UIKit)
                self?.releaseTimeBehind()
                #endif
                // About once a day, a backup to the app's iCloud Drive folder (where it has one).
                if let self { Task { await Backups.backUpIfDue(self) } }
            }
        }
        #if canImport(AppKit)
        center.addObserver(forName: NSApplication.willTerminateNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.mailboxWatch?.stop()
            }
        }
        #endif
    }

    /// The system gave background time: read the calendars for changes made while the app wasn't running,
    /// catch up, send and fetch files, plan the reminders.
    func backgroundRefresh() async {
        await refresh()
        calendars.watch()
        await calendars.readSwitchedOn()
        await syncNow()
    }

    #if canImport(UIKit)
    /// The time the system gives an app that has just gone behind, held so a change made in the Calendar app
    /// meanwhile is read and sent; given back when the app comes to the front or the system wants it.
    private var timeBehind: UIBackgroundTaskIdentifier = .invalid

    private func holdTimeBehind() {
        guard timeBehind == .invalid, phase == .member else { return }
        timeBehind = UIApplication.shared.beginBackgroundTask(withName: "calendar changes") { [weak self] in
            MainActor.assumeIsolated { self?.releaseTimeBehind() }
        }
    }

    private func releaseTimeBehind() {
        guard timeBehind != .invalid else { return }
        UIApplication.shared.endBackgroundTask(timeBehind)
        timeBehind = .invalid
    }
    #endif

    // MARK: Photos

    private let photoCache = NSCache<NSString, PlatformImage>()

    #if canImport(UIKit)
    /// Photos kept as files, from this phone's folder only: a picture never waits on the network. Photos from
    /// the other phones arrive with keeping in step, and `photosVersion` tells pictures to look again.
    var photoLoader: PhotoLoader {
        PhotoLoader { [weak self] id in await self?.photoImage(id) }
    }
    #endif

    /// Loads a household photo kept on disk, cached in memory.
    func photoImage(_ id: RowID) async -> PlatformImage? {
        if let cached = photoCache.object(forKey: id as NSString) { return cached }
        guard let url = await photoFileURL(id), let image = PlatformImage.loadFromFile(url.path) else { return nil }
        photoCache.setObject(image, forKey: id as NSString)
        return image
    }

    /// Makes a photo someone's picture: downscaled, kept as a file, sent to the other phones.
    @discardableResult
    func setPhoto(_ image: PlatformImage, for entity: RowID, revision: String? = nil) async throws -> Done {
        let path = try Photos.prepare(image)
        defer { try? FileManager.default.removeItem(at: path) }
        return try await change { try await $0.setPhoto(entity, path: path, revision: revision) }
    }

    // MARK: Photo picks

    private let thumbnailCache: NSCache<NSString, PhotoThumb> = {
        let c = NSCache<NSString, PhotoThumb>()
        c.countLimit = 240
        return c
    }()

    /// Where a household file is on this phone; nil while it hasn't come from the phone that kept it.
    func photoFileURL(_ file: RowID) async -> URL? {
        let access = accessGeneration
        let url = try? await core.filePath(file)
        return access == accessGeneration ? url : nil
    }

    /// A household photo drawn small, its long side at most `pixels`, made off the main thread and kept: a grid of
    /// 60 proofs never decodes 60 whole photos. Nil while the file isn't here; `photosVersion` moving on says to
    /// look again.
    func photoThumbnail(_ file: RowID, pixels: Int) async -> CGImage? {
        let key = "\(file)|\(pixels)" as NSString
        if let kept = thumbnailCache.object(forKey: key) { return kept.image }
        let access = accessGeneration
        guard let url = await photoFileURL(file) else { return nil }
        let made = await Task.detached(priority: .userInitiated) { () -> PhotoThumb? in
            PhotosProof.thumbnail(contentsOf: url, pixels: pixels).map { PhotoThumb($0) }
        }.value
        guard let made, access == accessGeneration else { return nil }
        thumbnailCache.setObject(made, forKey: key)
        return made.image
    }

}

/// "Is this the same calendar?": this phone's calendar looks like one another phone already shares.
struct SameCalendarQuestion: Identifiable, Equatable, Sendable {
    /// This phone's calendar.
    let key: String
    let name: String
    /// The household's calendar it looks like.
    let calendar: RowID
    var id: String { key }
}

extension HomeStore {
    /// On launch: a device that belongs from before devices said their kind (its own row reads `unknown` in
    /// `devices`) says it once, so the core can tell a phone from a tablet. `type` is this device's
    /// (`PlatformDevice.coreDeviceType`). Quietly does nothing when it can't: it's asked again next launch.
    func sayDeviceTypeIfUnknown(_ type: String = PlatformDevice.coreDeviceType) async {
        guard phase == .member else { return }
        if status?.onFamilyScreen == true {
            guard (try? await core.deviceSettings())?.deviceType == "unknown" else { return }
        } else {
            guard let devices = try? await core.devices(), PlatformDevice.needsToSayType(devices) else { return }
        }
        _ = try? await change { try await $0.setDeviceType(type) }
    }
}

extension HomeStore {
    func saveList(_ request: CoreRequest<Done>) async throws -> Done {
        try await change { try await $0.perform(request) }
    }

    /// Today, Lists and dictation submit the item that left the field. A
    /// response from an earlier membership cannot refill the new draft.
    @discardableResult
    func saveItem(_ item: ListEntryDraft.Unsent, from draft: ListEntryDraft, restore: Bool = true) async throws -> Done {
        guard listDrafts[item.list] === draft else { throw CancellationError() }
        do {
            guard !cannotChange else { throw CancellationError() }
            return try await saveList(item.request)
        } catch {
            guard listDrafts[item.list] === draft else { throw CancellationError() }
            if restore { draft.recover(item) }
            throw error
        }
    }
}
