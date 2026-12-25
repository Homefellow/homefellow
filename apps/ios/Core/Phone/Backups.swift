import CryptoKit
import Foundation

// Backups (formats section 15, "A backup"): a copy of the household sealed to the recovery key, as one file, with
// no photos. About once a day while the app is used, one is written to the app's folder in the person's iCloud
// Drive. Each writer keeps its preceding verified generation. Manual export also works without a cloud account.
// Restoring is loading one on a phone that belongs (after recovering): `backupInfo` first, so a backup whose maker
// has been removed is never offered as if it would load.
//
// THE SEAM: the iCloud Drive folder exists only when the app is signed with the iCloud Documents capability (a
// container `iCloud.org.homefellow.app`). Without it `FileManager.url(forUbiquityContainerIdentifier:)` is nil,
// automatic backups don't happen, Settings says so, and saving by hand works as ever.

@MainActor
enum Backups {
    /// How often a backup is made automatically: about a day, when the app is used.
    static let every = TimeInterval(ClientLimits.automaticBackupHours) * 3600

    /// The app's own folder in iCloud Drive, or nil where iCloud Drive isn't available to the app.
    nonisolated static func iCloudFolder() -> URL? {
        guard !AppleChannel.current.isolated, let container = FileManager.default.url(forUbiquityContainerIdentifier: nil) else { return nil }
        return container.appendingPathComponent("Documents", isDirectory: true)
    }

    /// The name is a new capability-free identifier on every write. A stale
    /// device or an installation using the original filename cannot replace it.
    struct Generation: Codable, Equatable, Sendable {
        let id: UUID
        let position: UInt64
        let listVersion: UInt64
        let keyNumber: UInt32
        let digest: String

        init?(_ file: CopyFile, after prior: Generation?) {
            guard let receipt = file.coverage, receipt.ready,
                  file.position >= (prior?.position ?? 0),
                  receipt.listVersion >= (prior?.listVersion ?? 0),
                  receipt.keyNumber >= (prior?.keyNumber ?? 0) else { return nil }
            id = UUID()
            position = file.position
            listVersion = receipt.listVersion
            keyNumber = receipt.keyNumber
            digest = file.sha256
        }

        func url(in folder: URL) -> URL {
            folder.appendingPathComponent("Homefellow \(position) \(id.uuidString).hfbackup")
        }
    }

    /// Older timestamps and the original household file are left intact.
    struct Last: Codable, Equatable, Sendable {
        let at: Date
        let place: String
        var generation: Generation?
        var preceding: Generation?
    }

    /// The app can open a different household or a different person's copy on
    /// this device. A trip through Family Screen hides the history until its
    /// original owner returns. Old, unscoped timestamps do not identify one.
    @MainActor
    struct History {
        let owner: String
        let defaults: UserDefaults

        init?(status: DeviceStatus?, defaults: UserDefaults) {
            guard let status, status.state == .member, !status.onFamilyScreen,
                  status.personNeeded != true, let person = status.person,
                  let household = status.household, !household.isEmpty,
                  !status.device.isEmpty, !person.isEmpty else { return nil }
            switch status.role {
            case "grown_up", "child": break
            case nil where status.adult != nil: break
            default: return nil
            }
            owner = "backups.\(household).\(status.device).\(person)"
            self.defaults = defaults
        }

        var last: Last? {
            get { defaults.data(forKey: owner + ".last").flatMap { try? JSONDecoder().decode(Last.self, from: $0) } }
            nonmutating set { defaults.set(newValue.flatMap { try? JSONEncoder().encode($0) }, forKey: owner + ".last") }
        }

        var handSavedAt: Date? {
            get { defaults.object(forKey: owner + ".hand") as? Date }
            nonmutating set { defaults.set(newValue, forKey: owner + ".hand") }
        }

        var keyChangedAt: Date? {
            get { defaults.object(forKey: owner + ".changed") as? Date }
            nonmutating set { defaults.set(newValue, forKey: owner + ".changed") }
        }

        var handSavedOutOfDate: Bool { Backups.outOfDate(savedAt: handSavedAt, keyChangedAt: keyChangedAt) }

        // Rust finishes preparing the sealed copy before a provider receives
        // it. Preserve an outstanding renewal if the provider is unavailable.
        var needsDelivery: Bool {
            get { defaults.bool(forKey: owner + ".due") }
            nonmutating set { defaults.set(newValue, forKey: owner + ".due") }
        }

        func noteChange(now: Date = .now) {
            if keyChangedAt == nil || (handSavedAt ?? .distantPast) > (keyChangedAt ?? .distantPast) {
                keyChangedAt = now
            }
            needsDelivery = true
        }

        func due(now: Date = .now) -> Bool { needsDelivery || Backups.due(last: last, now: now) }
    }

    static func due(last: Last?, now: Date = .now) -> Bool {
        guard let last, last.at <= now else { return true }
        return now.timeIntervalSince(last.at) >= every
    }

    static func outOfDate(savedAt: Date?, keyChangedAt: Date?) -> Bool {
        guard let savedAt, let keyChangedAt else { return false }
        return keyChangedAt > savedAt
    }

    private static var writing: Set<String> = []

    static func writeIfWanted(_ store: HomeStore) async {
        guard store.status?.backupWanted == true, let history = store.backupHistory else { return }
        if store.status?.recoveryWordsChanged == true { history.noteChange() }
        else { history.needsDelivery = true }
        await backUpIfDue(store)
    }

    static func backUpIfDue(_ store: HomeStore) async {
        guard !store.isPreview, store.phase == .member, let status = store.status,
              status.hasRecoveryCode == true, let history = store.backupHistory, history.due(),
              writing.insert(history.owner).inserted else { return }
        defer { writing.remove(history.owner) }
        let access = store.accessGeneration
        guard let folder = await Task.detached(operation: { iCloudFolder() }).value,
              access == store.accessGeneration, !Task.isCancelled else { return }
        // Persist before preparation. An interrupted delivery is retried even
        // when Rust has already cleared its separate local export flag.
        history.needsDelivery = true
        guard status.unsent == 0, status.waitingForCopy != true, status.copyState != "gap" else { return }
        do {
            let file = try await prepare(store)
            defer { file.discard() }
            try await file.deliver(in: folder, store: store, history: history)
        } catch {
            // The previous two generations and the retry flag remain intact.
        }
    }

    nonisolated static func digest(_ url: URL) throws -> String {
        let file = try FileHandle(forReadingFrom: url)
        defer { try? file.close() }
        var hash = SHA256()
        while let bytes = try file.read(upToCount: 256 * 1024), !bytes.isEmpty {
            hash.update(data: bytes)
        }
        return hash.finalize().map { String(format: "%02x", $0) }.joined()
    }

    /// The manual panel can replace a user-selected file only with a complete
    /// export. Coordinated automatic writes always use a fresh name.
    nonisolated static func install(_ source: URL, at target: URL, digest expected: String? = nil,
                                    replace: Bool = true) throws {
        let bytes = try Data(contentsOf: source, options: .mappedIfSafe)
        guard !bytes.isEmpty else { throw CocoaError(.fileReadCorruptFile) }
        if let expected, try digest(source) != expected { throw CocoaError(.fileReadCorruptFile) }
        if replace { try bytes.write(to: target, options: .atomic) }
        else { try bytes.write(to: target, options: .withoutOverwriting) }
        if let expected, try digest(target) != expected { throw CocoaError(.fileReadCorruptFile) }
    }

    nonisolated static func deliver(_ source: URL, to target: URL, digest: String) throws {
        try FileManager.default.createDirectory(at: target.deletingLastPathComponent(), withIntermediateDirectories: true)
        var error: NSError?
        var outcome: Result<Void, Error>?
        NSFileCoordinator().coordinate(writingItemAt: target, options: [], error: &error) { url in
            outcome = Result { try install(source, at: url, digest: digest, replace: false) }
        }
        if let error { throw error }
        guard let outcome else { throw CocoaError(.fileWriteUnknown) }
        try outcome.get()
    }

    /// Only retire an app-generated third generation whose bytes still match
    /// this owner's history. Never remove an imported or legacy file.
    nonisolated static func retire(_ old: Generation, in folder: URL) {
        var error: NSError?
        NSFileCoordinator().coordinate(writingItemAt: old.url(in: folder), options: .forDeleting, error: &error) { url in
            guard (try? digest(url)) == old.digest else { return }
            try? FileManager.default.removeItem(at: url)
        }
    }

    private static func discard(_ file: URL) {
        try? FileManager.default.removeItem(at: file.deletingLastPathComponent())
    }

    /// The Mac panel or iOS activity owns this temporary copy for its lifetime.
    struct Export: Identifiable {
        let url: URL
        var id: String { url.path }
        fileprivate let access: Int
        fileprivate let owner: String
        fileprivate let made: Date
        let file: CopyFile
        var ready: Bool { file.coverage?.ready == true }

        @MainActor func deliver(in folder: URL, store: HomeStore, history: History) async throws {
            try store.checkAccess(access)
            let last = history.last
            guard history.owner == owner, let next = Generation(file, after: last?.generation) else { return }
            let source = url
            try Task.checkCancellation()
            try await Task.detached {
                try Backups.deliver(source, to: next.url(in: folder), digest: next.digest)
            }.value
            try store.checkAccess(access)
            try Task.checkCancellation()
            // A rotation or a newer writer can win while the provider is busy.
            let info = try await store.read { try await $0.backupInfo(path: source) }
            guard info.currentKey == true, info.thisHousehold, info.makerBelongs,
                  info.position == next.position, history.last == last, store.backupHistory?.owner == owner else { return }
            history.last = Last(at: made, place: PlatformWords.iCloudFolder,
                                generation: next, preceding: last?.generation)
            history.needsDelivery = false
            if let old = last?.preceding, let prior = last?.generation, prior.id != old.id, old.id != next.id {
                await Task.detached {
                    guard (try? Backups.digest(prior.url(in: folder))) == prior.digest else { return }
                    Backups.retire(old, in: folder)
                }.value
            }
        }

        @MainActor func isCurrent(in store: HomeStore) -> Bool {
            store.accessGeneration == access && store.backupHistory?.owner == owner
        }

        @MainActor func discard() { Backups.discard(url) }

        @MainActor func finish(in store: HomeStore, completed: Bool) {
            defer { discard() }
            guard completed, store.accessGeneration == access,
                  let history = store.backupHistory, history.owner == owner else { return }
            guard ready else { history.needsDelivery = true; return }
            history.handSavedAt = max(made, history.handSavedAt ?? .distantPast)
        }

        @MainActor func save(to target: URL, in store: HomeStore) async throws {
            try store.checkAccess(access)
            try Task.checkCancellation()
            let source = url
            let expected = file.sha256
            if ready {
                let info = try await store.read { try await $0.backupInfo(path: source) }
                guard info.currentKey == true, info.thisHousehold, info.makerBelongs else {
                    throw CocoaError(.fileReadUnknown)
                }
            }
            let replace = ready
            try await Task.detached { try Backups.install(source, at: target, digest: expected, replace: replace) }.value
            try store.checkAccess(access)
            finish(in: store, completed: true)
        }
    }

    static func prepare(_ store: HomeStore) async throws -> Export {
        guard let history = store.backupHistory else { throw CancellationError() }
        let access = store.accessGeneration
        let made = Date.now
        let (url, file) = try await validatedCopy(store)
        guard access == store.accessGeneration else { discard(url); throw CancellationError() }
        return Export(url: url, access: access, owner: history.owner, made: made, file: file)
    }

    /// Debug proof uses the same byte verification as the export controls.
    static func write(_ store: HomeStore) async throws -> URL {
        try await validatedCopy(store).0
    }

    private static func validatedCopy(_ store: HomeStore) async throws -> (URL, CopyFile) {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("backup-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let name = (store.household?.name ?? "Homefellow").replacingOccurrences(of: "/", with: " ")
        let url = dir.appendingPathComponent("\(name) backup.hfbackup")
        do {
            let copy = try await store.read { try await $0.writeBackup(path: url) }
            try Task.checkCancellation()
            let actual = try url.resourceValues(forKeys: [.fileSizeKey, .isRegularFileKey])
            guard copy.path == url.path, actual.isRegularFile == true, let size = actual.fileSize,
                  size > 0, copy.length == UInt64(size) else { throw CocoaError(.fileReadCorruptFile) }
            if copy.coverage?.currentKey == false || copy.coverage?.makerBelongs == false {
                throw CocoaError(.fileReadUnknown)
            }
            let actualDigest = try await Task.detached { try digest(url) }.value
            guard actualDigest == copy.sha256 else { throw CocoaError(.fileReadCorruptFile) }
            try Task.checkCancellation()
            return (url, copy)
        } catch {
            discard(url)
            throw error
        }
    }

    /// A backup the person chose, or the one in iCloud Drive, copied where the core can read it (a file from the
    /// Files app is only readable while its security scope is open).
    nonisolated static func readable(_ url: URL) throws -> URL {
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        let copy = FileManager.default.temporaryDirectory.appendingPathComponent("restore-\(UUID().uuidString).hfbackup")
        var error: NSError?
        var copyError: Error?
        NSFileCoordinator().coordinate(readingItemAt: url, options: .withoutChanges, error: &error) { u in
            do { try FileManager.default.copyItem(at: u, to: copy) } catch { copyError = error }
        }
        if let e = error ?? copyError {
            try? FileManager.default.removeItem(at: copy)
            throw e
        }
        return copy
    }
}
