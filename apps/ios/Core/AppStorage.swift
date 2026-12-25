import Foundation

// Single namespaced, backup-excluded local storage root for all app-owned data on iOS, iPadOS, and macOS:
//   Application Support/org.homefellow.app/
//     household/            SQLite database & household files (encrypted/authenticated on device)
//     Models/               Ask on-device GGUF weights
//     ask-log.jsonl         Ask local diagnostics (written beside Models/)
//     resting-photos/       Family Screen local photo frame cache
//     setup-photos/         Temporary onboarding photos
//     setup-photos-waiting/ Onboarding photos awaiting retry
//     setup-draft.json      In-progress onboarding draft (kept out of iCloud-backed UserDefaults)
//     setup-photos-waiting.json
//
// Setting `isExcludedFromBackup = true` on the parent directory guarantees that every child (including lazily
// created files like `ask-log.jsonl` and WAL sidecars) stays out of iCloud Backup / Time Machine snapshots.
// A restored device always starts clean without a stale copy of the database, so the user recovers cleanly via
// iCloud Keychain, 24 recovery words, side-by-side transfer, or an invite.

enum AppStorage {
    /// The app's bundle identifier: `org.homefellow.app`, or `org.homefellow.app.dev` for a device test build
    /// (tools/harness/device.py), so a test build on a Mac never shares a folder or Keychain items with the real app.
    static let namespace: String = {
        if let build = AppleChannel.current.independent { return build.bundleID }
        let id = Bundle.main.bundleIdentifier ?? ""
        return id.hasPrefix("org.homefellow.app") ? id : "org.homefellow.app"
    }()

    /// Root directory: `Application Support/org.homefellow.app/`, created and marked `isExcludedFromBackup = true`.
    static let root: URL = {
        let base = (try? FileManager.default.url(
            for: .applicationSupportDirectory,
            in: .userDomainMask,
            appropriateFor: nil,
            create: true
        )) ?? FileManager.default.temporaryDirectory
        let dir = base.appendingPathComponent(namespace, isDirectory: true)
        ensureExcludedDirectory(dir)
        return dir
    }()

    /// An unsandboxed Mac shares its cache and temporary roots with the stable app.
    static func cacheRoot(_ base: URL) -> URL {
        AppleChannel.current.restrictsMailbox ? base.appendingPathComponent(namespace, isDirectory: true) : base
    }

    static var household: URL {
        let dir = root.appendingPathComponent("household", isDirectory: true)
        ensureExcludedDirectory(dir)
        return dir
    }

    static var models: URL {
        let dir = root.appendingPathComponent("Models", isDirectory: true)
        ensureExcludedDirectory(dir)
        return dir
    }

    static var voiceModels: URL {
        let dir = root.appendingPathComponent("VoiceModels", isDirectory: true)
        ensureExcludedDirectory(dir)
        return dir
    }

    static var restingPhotos: URL {
        let dir = root.appendingPathComponent("resting-photos", isDirectory: true)
        ensureExcludedDirectory(dir)
        return dir
    }

    static var setupPhotos: URL {
        let dir = root.appendingPathComponent("setup-photos", isDirectory: true)
        ensureExcludedDirectory(dir)
        return dir
    }

    static var setupPhotosWaiting: URL {
        let dir = root.appendingPathComponent("setup-photos-waiting", isDirectory: true)
        ensureExcludedDirectory(dir)
        return dir
    }

    static var setupDraftFile: URL {
        root.appendingPathComponent("setup-draft.json")
    }

    static var setupPhotosWaitingFile: URL {
        root.appendingPathComponent("setup-photos-waiting.json")
    }

    /// Creates `dir` if needed and sets `isExcludedFromBackup = true`.
    static func ensureExcludedDirectory(_ dir: URL) {
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var target = dir
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? target.setResourceValues(values)
    }

    /// A transient failure to reach Application Support must never create
    /// an unrelated identity in a temporary directory.
    static func localCopy() throws -> HouseholdFiles {
        let base = try FileManager.default.url(for: .applicationSupportDirectory, in: .userDomainMask,
                                               appropriateFor: nil, create: true)
        let folder = base.appendingPathComponent(namespace, isDirectory: true)
        guard root.standardizedFileURL == folder.standardizedFileURL else { throw CocoaError(.fileNoSuchFile) }
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        return HouseholdFiles(root: root)
    }
}

/// A durable marker belongs to one local copy. A failed removal stops open
/// until the owner chooses to finish. Never touch downloaded models, synced
/// recovery material, or backups in a provider's folder.
struct HouseholdFiles: Sendable {
    let root: URL
    private var marker: URL { root.appendingPathComponent("reset-in-progress") }
    private var items: [String] {
        ["setup-draft.json", "setup-photos-waiting.json", "setup-photos", "setup-photos-waiting",
         "resting-photos", "household"]
    }

    func waitingForReset() throws -> Bool {
        try FileManager.default.contentsOfDirectory(atPath: root.path).contains(marker.lastPathComponent)
    }

    func reset(deleteDeviceKeys: () throws -> Void, clearPreferences: () -> Void) throws {
        let files = FileManager.default
        if try !waitingForReset() {
            try Data([1]).write(to: marker, options: .atomic)
        }
        let names = try files.contentsOfDirectory(atPath: root.path)
        for item in items where names.contains(item) {
            try files.removeItem(at: root.appendingPathComponent(item))
        }
        let remaining = try files.contentsOfDirectory(atPath: root.path)
        guard Set(items).isDisjoint(with: remaining) else { throw CocoaError(.fileWriteUnknown) }
        try deleteDeviceKeys()
        clearPreferences()
        try files.removeItem(at: marker)
    }

    func reset() throws {
        try reset(deleteDeviceKeys: { try KeychainStore().deleteDeviceOnly() }) {
            for name in ["setup.underway", "setup.step", "setup.draft", "setup.photosWaiting",
                         "calendars.on", "calendars.alreadyHere", "store.lastCaughtUp"] {
                UserDefaults.standard.removeObject(forKey: name)
            }
            RecoveryMade.reset()
        }
    }
}
