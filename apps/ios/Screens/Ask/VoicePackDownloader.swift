import Foundation
import Network
import Observation

// Downloads and installs Ask's on-device voice models (assets/lists/voice_models.json) using the
// same rules as ModelDownloader: waits for Wi-Fi unless mobile data is allowed, leaves 2 GB free
// on the device, verifies every file's SHA-256 and unpacks `.tar.bz2` archives through Rust
// (`voiceInstallAsset`), keeps files out of backups (`AppStorage.voiceModels`), and lets the user
// download every recommended voice model in one go.

/// Overall status of the recommended voice pack download.
enum VoicePackState: Equatable, Sendable {
    case notStarted
    case waitingForWiFi
    case downloading(itemIndex: Int, itemCount: Int, currentName: String, doneBytes: Int64, totalBytes: Int64)
    case installing(itemIndex: Int, itemCount: Int, currentName: String)
    case stopped
    case notEnoughSpace(needed: Int64, free: Int64)
    case damaged(modelName: String)
    case ready
}

/// Pure helpers for resolving which voice assets belong to a recommended pack and calculating
/// combined byte progress (kept pure so unit tests run without network or disk I/O).
enum VoicePackPlanner {
    /// Resolves the ordered list of models in `plan` (`vad`, `kws`, `stt`, `tts`) from `catalog`.
    static func entries(for plan: VoicePlan, in catalog: [VoiceModelEntry]) -> [VoiceModelEntry] {
        let ids = [plan.vadId, plan.kwsId, plan.sttId, plan.ttsId].compactMap { $0 }
        let byId = Dictionary(uniqueKeysWithValues: catalog.map { ($0.id, $0) })
        return ids.compactMap { byId[$0] }
    }

    /// Fallback recommended pack directly from the bundled catalog for this Apple platform and RAM.
    static func defaultEntries(
        in catalog: [VoiceModelEntry] = VoiceModelEntry.bundled,
        memoryBytes: UInt64 = ProcessInfo.processInfo.physicalMemory
    ) -> [VoiceModelEntry] {
        VoiceRole.allCases.compactMap { role in
            let eligible = catalog.filter {
                $0.role == role && $0.supportsCurrentPlatform && $0.memoryNeeded <= memoryBytes
            }
            return eligible.first(where: \.recommended) ?? eligible.max(by: { $0.memoryNeeded < $1.memoryNeeded })
        }
    }

    /// Remaining download bytes for models not yet installed.
    static func missingBytes(entries: [VoiceModelEntry], installedIds: Set<String>) -> Int64 {
        entries.filter { !installedIds.contains($0.id) }.reduce(0) { $0 + $1.bytes }
    }

    /// Human-readable size label (`about 229 MB`).
    static func sizeLabel(bytes: Int64) -> String {
        let mb = max(1, Int((Double(bytes) / 1_000_000.0).rounded()))
        return "about \(mb) MB"
    }

    /// Plain-language status sentence for Settings.
    static func statusLine(state: VoicePackState, missingBytes: Int64, deviceWord: String) -> String {
        switch state {
        case .notStarted:
            if missingBytes > 0 {
                return "Not downloaded yet (\(sizeLabel(bytes: missingBytes)))"
            }
            return "Ready on this \(deviceWord)"
        case .waitingForWiFi:
            return "Waiting for Wi-Fi"
        case .downloading(let idx, let count, let name, let done, let total):
            let doneMB = Int(done / 1_000_000)
            let totalMB = max(1, Int(total / 1_000_000))
            return "Downloading \(idx) of \(count): \(name) (\(doneMB) of \(totalMB) MB)"
        case .installing(let idx, let count, let name):
            return "Checking \(idx) of \(count): \(name)…"
        case .stopped:
            return "Download paused — tap Download voice pack to continue"
        case .notEnoughSpace(let needed, let free):
            let short = max(1, Int((Double(needed - free) / 1_000_000_000.0).ceilOrOne))
            return "Not enough room on this \(deviceWord): free up about \(short) GB"
        case .damaged(let name):
            return "\(name) didn't check out — tap Download voice pack to try again"
        case .ready:
            return "Voice is ready on this \(deviceWord)"
        }
    }
}

private extension Double {
    var ceilOrOne: Double { max(1, Foundation.ceil(self)) }
}

/// Manages on-device voice model downloads, SHA-256 verification, and safe archive unpacking.
@MainActor
@Observable
final class VoicePackDownloader {
    /// Backup-excluded folder holding installed voice models (`VoiceModels/`).
    nonisolated static let folder: URL = AppStorage.voiceModels
    /// Room left free on the device after downloading, matching `ModelDownloader.spareBytes`.
    nonisolated static let spareBytes: Int64 = ModelDownloader.spareBytes

    static let shared = VoicePackDownloader()

    private(set) var state: VoicePackState = .notStarted
    private(set) var installedIds: Set<String> = []
    private(set) var network: AskNetwork = .unknown

    @ObservationIgnored private let pathMonitor = NWPathMonitor()
    @ObservationIgnored private var activeTask: Task<Void, Never>?
    @ObservationIgnored private var activeEntries: [VoiceModelEntry] = []

    init() {
        // Scan installed voice packs off the main thread so first access to VoicePackDownloader.shared never stalls UI.
        Task { await refreshInstalledAsync() }
        pathMonitor.pathUpdateHandler = { [weak self] p in
            let mobileOnly = p.status == .satisfied
                && p.usesInterfaceType(.cellular)
                && !p.usesInterfaceType(.wifi)
                && !p.usesInterfaceType(.wiredEthernet)
            let net: AskNetwork = p.status != .satisfied ? .offline
                : (mobileOnly || p.isExpensive) ? .mobileOnly
                : p.isConstrained ? .lowData
                : .wifi
            Task { @MainActor in
                self?.network = net
                if net == .wifi, self?.state == .waitingForWiFi, let entries = self?.activeEntries, !entries.isEmpty {
                    self?.download(entries: entries, mobileData: false)
                }
            }
        }
        pathMonitor.start(queue: DispatchQueue(label: "org.homefellow.app.voice.path"))
    }

    /// Re-checks installed markers on disk against `assets/lists/voice_models.json`.
    func refreshInstalled(entries: [VoiceModelEntry] = VoicePackPlanner.defaultEntries()) {
        let present = Self.scanInstalled(folderPath: Self.folder.path, all: VoiceModelEntry.bundled)
        applyInstalled(present, entries: entries)
    }

    /// Off-main-thread check of installed voice pack markers on disk.
    func refreshInstalledAsync(entries: [VoiceModelEntry] = VoicePackPlanner.defaultEntries()) async {
        let folderPath = Self.folder.path
        let all = VoiceModelEntry.bundled
        let present = await Task.detached(priority: .utility) {
            Self.scanInstalled(folderPath: folderPath, all: all)
        }.value
        applyInstalled(present, entries: entries)
    }

    nonisolated private static func scanInstalled(folderPath: String, all: [VoiceModelEntry]) -> Set<String> {
        var present = Set<String>()
        for entry in all {
            if voiceAssetInstalled(destDir: folderPath, modelId: entry.id, expectedSha256: entry.sha256) {
                present.insert(entry.id)
            }
        }
        return present
    }

    private func applyInstalled(_ present: Set<String>, entries: [VoiceModelEntry]) {
        installedIds = present
        if activeTask == nil {
            let allPackHere = !entries.isEmpty && entries.allSatisfy { present.contains($0.id) }
            state = allPackHere ? .ready : .notStarted
        }
    }

    /// Returns whether `entry` is already installed and verified on disk.
    func isInstalled(_ entry: VoiceModelEntry) -> Bool {
        installedIds.contains(entry.id)
    }

    /// Installed filesystem path for `entry` (file path for `.onnx`/`.ort`, directory for `.tar.bz2`).
    nonisolated static func installedPath(for entry: VoiceModelEntry) -> URL {
        if entry.file.lowercased().hasSuffix(".tar.bz2") {
            return folder.appendingPathComponent(entry.id, isDirectory: true)
        }
        return folder.appendingPathComponent(entry.file)
    }

    /// Downloads every missing recommended voice model for `plan` in one go.
    func downloadRecommendedPack(plan: VoicePlan?, catalog: [VoiceModelEntry] = VoiceModelEntry.bundled, mobileData: Bool = false) {
        let entries = plan.map { VoicePackPlanner.entries(for: $0, in: catalog) }
            ?? VoicePackPlanner.defaultEntries(in: catalog)
        download(entries: entries, mobileData: mobileData)
    }

    /// Downloads one specific voice model (for example an optional multilingual STT upgrade).
    func downloadModel(_ entry: VoiceModelEntry, mobileData: Bool = false) {
        download(entries: [entry], mobileData: mobileData)
    }

    /// Downloads every missing entry in `entries` sequentially with combined byte progress.
    func download(entries: [VoiceModelEntry], mobileData: Bool = false) {
        guard RustVoiceAudioRuntime.available else { return }
        refreshInstalled(entries: entries)
        let missing = entries.filter { !installedIds.contains($0.id) }
        guard !missing.isEmpty else {
            state = .ready
            return
        }

        activeEntries = entries

        // Enforce 2 GB free-space cushion just like ModelDownloader.
        let neededBytes = missing.reduce(Int64(0)) { $0 + $1.bytes } + Self.spareBytes
        let freeBytes = Self.availableBytes()
        if freeBytes > 0 && freeBytes < neededBytes {
            state = .notEnoughSpace(needed: neededBytes, free: freeBytes)
            return
        }

        if !mobileData && (network == .mobileOnly || network == .lowData) {
            state = .waitingForWiFi
            return
        }

        activeTask?.cancel()
        let totalPackBytes = entries.reduce(Int64(0)) { $0 + $1.bytes }
        let alreadyDoneBytes = entries
            .filter { installedIds.contains($0.id) }
            .reduce(Int64(0)) { $0 + $1.bytes }

        activeTask = Task { [weak self] in
            guard let self else { return }
            var completedBytes = alreadyDoneBytes
            let totalCount = missing.count

            for (offset, entry) in missing.enumerated() {
                if Task.isCancelled {
                    self.state = .stopped
                    self.activeTask = nil
                    return
                }
                let step = offset + 1
                guard let urlString = entry.url, let remoteURL = URL(string: urlString), remoteURL.scheme == "https" else {
                    self.state = .damaged(modelName: entry.name)
                    self.activeTask = nil
                    return
                }

                self.state = .downloading(
                    itemIndex: step,
                    itemCount: totalCount,
                    currentName: entry.name,
                    doneBytes: completedBytes,
                    totalBytes: totalPackBytes
                )

                do {
                    let tempDownload = Self.folder.appendingPathComponent(entry.file + ".part")
                    try await self.fetchFile(
                        from: remoteURL,
                        to: tempDownload,
                        allowCellular: mobileData,
                        onProgress: { [weak self] itemDone in
                            Task { @MainActor in
                                self?.state = .downloading(
                                    itemIndex: step,
                                    itemCount: totalCount,
                                    currentName: entry.name,
                                    doneBytes: min(totalPackBytes, completedBytes + itemDone),
                                    totalBytes: totalPackBytes
                                )
                            }
                        }
                    )

                    self.state = .installing(itemIndex: step, itemCount: totalCount, currentName: entry.name)

                    let stagingNamed = Self.folder.appendingPathComponent(entry.file)
                    try? FileManager.default.removeItem(at: stagingNamed)
                    try FileManager.default.moveItem(at: tempDownload, to: stagingNamed)

                    let destPath = Self.folder.path
                    let srcPath = stagingNamed.path
                    try await Task.detached(priority: .utility) {
                        _ = try voiceInstallAsset(
                            downloadedPath: srcPath,
                            modelId: entry.id,
                            expectedSha256: entry.sha256,
                            destDir: destPath
                        )
                    }.value

                    completedBytes += entry.bytes
                    self.installedIds.insert(entry.id)
                } catch is CancellationError {
                    self.state = .stopped
                    self.activeTask = nil
                    return
                } catch {
                    if case VoiceRuntimeError.EngineFailed = error {
                        self.state = .damaged(modelName: entry.name)
                    } else {
                        self.state = .stopped
                    }
                    self.activeTask = nil
                    return
                }
            }

            self.activeTask = nil
            self.refreshInstalled(entries: entries)
        }
    }

    /// Stops an in-progress pack download; already-installed models remain ready on disk.
    func cancel() {
        activeTask?.cancel()
        activeTask = nil
        state = .stopped
    }

    /// Removes one installed voice model from disk.
    func removeModel(_ entry: VoiceModelEntry) {
        try? FileManager.default.removeItem(at: Self.installedPath(for: entry))
        try? FileManager.default.removeItem(at: Self.folder.appendingPathComponent("\(entry.id).installed"))
        try? FileManager.default.removeItem(at: Self.folder.appendingPathComponent(entry.file + ".part"))
        refreshInstalled()
    }

    /// Removes all installed voice models from disk.
    func removeAll() {
        cancel()
        if let contents = try? FileManager.default.contentsOfDirectory(at: Self.folder, includingPropertiesForKeys: nil) {
            for item in contents {
                try? FileManager.default.removeItem(at: item)
            }
        }
        installedIds = []
        state = .notStarted
    }

    /// Streams `url` straight to disk via `URLSessionDownloadTask` off the main thread (never byte-by-byte on `@MainActor`).
    private nonisolated func fetchFile(
        from url: URL,
        to destination: URL,
        allowCellular: Bool,
        onProgress: @escaping @Sendable (Int64) -> Void
    ) async throws {
        var req = URLRequest(url: url)
        req.allowsCellularAccess = allowCellular
        req.allowsExpensiveNetworkAccess = allowCellular
        req.allowsConstrainedNetworkAccess = allowCellular

        let delegate = VoiceDownloadDelegate(destination: destination, onProgress: onProgress)
        let config = URLSessionConfiguration.ephemeral
        config.allowsCellularAccess = allowCellular
        config.allowsExpensiveNetworkAccess = allowCellular
        config.allowsConstrainedNetworkAccess = allowCellular
        let session = URLSession(configuration: config, delegate: delegate, delegateQueue: nil)
        let task = session.downloadTask(with: req)

        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (cont: CheckedContinuation<Void, Error>) in
                delegate.start(continuation: cont, session: session)
                task.resume()
            }
        } onCancel: {
            task.cancel()
            session.invalidateAndCancel()
        }
    }

    private nonisolated static func availableBytes() -> Int64 {
        let values = try? folder.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey])
        return values?.volumeAvailableCapacityForImportantUsage ?? 0
    }
}

/// Native `URLSessionDownloadDelegate` streaming voice packs directly to disk at full wire speed.
private final class VoiceDownloadDelegate: NSObject, URLSessionDownloadDelegate, @unchecked Sendable {
    private let lock = NSLock()
    private let destination: URL
    private let onProgress: @Sendable (Int64) -> Void
    private var continuation: CheckedContinuation<Void, Error>?
    private var completedResult: Result<Void, Error>?
    private var session: URLSession?
    private var lastEmit = Date.distantPast
    private var moveError: Error?

    init(destination: URL, onProgress: @escaping @Sendable (Int64) -> Void) {
        self.destination = destination
        self.onProgress = onProgress
    }

    func start(continuation: CheckedContinuation<Void, Error>, session: URLSession) {
        lock.lock()
        if let result = completedResult {
            completedResult = nil
            lock.unlock()
            session.finishTasksAndInvalidate()
            switch result {
            case .success: continuation.resume()
            case .failure(let error): continuation.resume(throwing: error)
            }
            return
        }
        self.continuation = continuation
        self.session = session
        lock.unlock()
    }

    private func finish(_ result: Result<Void, Error>) {
        lock.lock()
        let cont = continuation
        continuation = nil
        if cont == nil {
            completedResult = result
        }
        let sess = session
        session = nil
        lock.unlock()
        sess?.finishTasksAndInvalidate()
        if let cont {
            switch result {
            case .success: cont.resume()
            case .failure(let error): cont.resume(throwing: error)
            }
        }
    }

    func urlSession(
        _ session: URLSession,
        downloadTask: URLSessionDownloadTask,
        didWriteData bytesWritten: Int64,
        totalBytesWritten: Int64,
        totalBytesExpectedToWrite: Int64
    ) {
        let now = Date()
        lock.lock()
        let shouldEmit = now.timeIntervalSince(lastEmit) >= 0.25
        if shouldEmit { lastEmit = now }
        lock.unlock()
        if shouldEmit {
            onProgress(totalBytesWritten)
        }
    }

    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
        guard let http = downloadTask.response as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
            lock.lock()
            moveError = URLError(.badServerResponse)
            lock.unlock()
            return
        }
        do {
            try FileManager.default.createDirectory(at: destination.deletingLastPathComponent(), withIntermediateDirectories: true)
            try? FileManager.default.removeItem(at: destination)
            try FileManager.default.moveItem(at: location, to: destination)
            let finalSize = (try? FileManager.default.attributesOfItem(atPath: destination.path)[.size] as? NSNumber)?.int64Value ?? 0
            onProgress(finalSize)
        } catch {
            lock.lock()
            moveError = error
            lock.unlock()
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        if let error {
            if (error as NSError).domain == NSURLErrorDomain, (error as NSError).code == NSURLErrorCancelled {
                finish(.failure(CancellationError()))
            } else {
                finish(.failure(error))
            }
            return
        }
        lock.lock()
        let err = moveError
        lock.unlock()
        if let err {
            finish(.failure(err))
        } else {
            finish(.success(()))
        }
    }
}
