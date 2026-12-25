import CryptoKit
import Darwin
import Foundation
import Network
import os
import Observation

// Ask's small model on this iPhone (docs/app.md section 19): a large file, so it's asked for first, waits for
// Wi-Fi unless told otherwise, carries on with the app closed (a background download), picks up where a break
// left it, shows its progress, can be cancelled, is checked against its checksum before it's used, is kept where
// backups don't reach, and can be removed in Settings.
//
// Where it comes from is a build setting, `HFModelBaseURL` in the app's Info.plist (HF_MODEL_BASE_URL in
// Config/Homefellow.xcconfig, empty in the repository): an https folder holding the files AskModels.swift names. A
// build with none offers only a computer at home.

/// Where the download stands.
enum DownloadState: Equatable, Sendable {
    /// Nothing downloaded or under way.
    case notStarted
    /// On mobile data, waiting for Wi-Fi.
    case waitingForWiFi
    /// Coming in.
    case downloading(done: Int64, total: Int64)
    /// It stopped (the connection broke, or the app was closed while it couldn't carry on); it resumes from there.
    case stopped
    /// Not enough room for it: what it needs free, and what this iPhone has.
    case notEnoughSpace(needed: Int64, free: Int64)
    /// "Checking the download…"
    case checking
    /// It didn't check out and was thrown away.
    case damaged
    /// On this iPhone and checked.
    case ready
}

/// The download of the small model, one for the app. One model is downloaded at a time: choosing another in "Ask
/// uses" switches to it, and once Ask uses it the others' files are removed (`keepOnly`), never before.
@MainActor
@Observable
final class ModelDownloader {
    /// The model this iPhone gets: the one chosen in "Ask uses", or the one recommended for its memory.
    private(set) var model: SmallModel
    /// Where it stands. A change that can change what Ask does next (not mere progress) is told to `changed`.
    private(set) var state: DownloadState = .notStarted {
        didSet {
            switch (oldValue, state) {
            case (.downloading, .downloading): break
            default: if oldValue != state { changed?() }
            }
        }
    }
    /// Told when the state or the network changes in a way that can change what happens next (AskReadyKeeper).
    @ObservationIgnored var changed: (() -> Void)?
    /// When progress was last shown: at most twice a second, so a download never busies the screen.
    @ObservationIgnored private var lastProgress = Date.distantPast
    /// Whether mobile data was allowed for this download ("Download now on mobile data").
    private(set) var mobileDataAllowed = false

    /// The folder the models are kept in: under `Application Support/org.homefellow.app/Models`, excluded from backups.
    nonisolated static let folder: URL = AppStorage.models

    /// The model's file here, once it's ready.
    var file: URL { Self.folder.appendingPathComponent(model.file) }

    @ObservationIgnored private var session: URLSession!
    @ObservationIgnored private let relay = DownloadRelay()
    @ObservationIgnored private let path = NWPathMonitor()
    @ObservationIgnored private var onMobileDataOnly = false
    /// The network as the download sees it, for deciding when to start on its own.
    private(set) var network: AskNetwork = .unknown {
        didSet { if oldValue != network { changed?() } }
    }
    @ObservationIgnored private var resumeFile: URL { Self.folder.appendingPathComponent(model.file + ".resume") }
    /// Tracks whether the saved `.resume` blob was produced by a task that allowed cellular access.
    @ObservationIgnored private var resumeAllowsCellular = false
    @ObservationIgnored private var backgroundEventsDone: CheckedContinuation<Void, Never>?
    /// Set by Cancel: the session then reports the cancelled task, with its part, and that isn't a break.
    @ObservationIgnored private var cancelledOnPurpose = false

    /// The background session's name, which the app's scene hands back when iOS wakes it for the download.
    nonisolated static let sessionID = AppStorage.namespace + ".model"
    /// Room left free on the phone after the file: the download never fills a phone.
    nonisolated static let spareBytes: Int64 = 2_000_000_000

    /// The one downloader. Its background session is made again with the same name on every launch, so a download
    /// that went on while the app was closed reports in.
    static let shared = ModelDownloader(model: chosen)

    /// Where the person's choice of model is kept on this iPhone.
    nonisolated static let choiceKey = "ask.smallModel"

    /// The model chosen earlier, if it still fits this phone (or the "For testing" override is enabled);
    /// otherwise the recommended one.
    static var chosen: SmallModel {
        let file = UserDefaults.standard.string(forKey: choiceKey)
        if UserDefaults.standard.bool(forKey: SmallModel.testingShowAllKey),
           let override = SmallModel.all.first(where: { $0.file == file }) {
            return override
        }
        return SmallModel.fitting().first { $0.file == file } ?? SmallModel.forPhone() ?? .lookups
    }

    init(model: SmallModel) {
        self.model = model
        let config = URLSessionConfiguration.background(withIdentifier: Self.sessionID)
        config.sessionSendsLaunchEvents = true
        config.isDiscretionary = false
        relay.owner = self
        session = URLSession(configuration: config, delegate: relay, delegateQueue: nil)
        prepareFolder()
        state = stateOnDisk()
        // A download that carried on while the app was closed: show where it has got to.
        let initialFile = model.file
        session.getAllTasks { [weak self] tasks in
            let running = tasks.first { $0.state == .running && Self.fileName(of: $0) == initialFile }
            let done = running?.countOfBytesReceived ?? 0
            Task { @MainActor in
                guard let self, running != nil, self.model.file == initialFile, self.state != .ready,
                      !self.cancelledOnPurpose else { return }
                self.state = .downloading(done: done, total: self.model.bytes)
            }
        }
        path.pathUpdateHandler = { [weak self] p in
            let mobileOnly = p.status == .satisfied && p.usesInterfaceType(.cellular) && !p.usesInterfaceType(.wifi) && !p.usesInterfaceType(.wiredEthernet)
            let network: AskNetwork = p.status != .satisfied ? .offline : (mobileOnly || p.isExpensive) ? .mobileOnly : p.isConstrained ? .lowData : .wifi
            Task { @MainActor in
                self?.network = network
                self?.pathChanged(mobileOnly: mobileOnly)
            }
        }
        path.start(queue: DispatchQueue(label: "org.homefellow.app.model.path"))
    }

    /// Where the current model stands on disk. A file is ready only if it's whole: the right size. (Its checksum
    /// was checked when it arrived, and is checked again if the model won't load.) Anything else under its name is
    /// thrown away. A part kept from an earlier try is picked up by Try again.
    nonisolated static func fileName(of task: URLSessionTask) -> String? {
        task.taskDescription.flatMap { $0.isEmpty ? nil : $0 }
            ?? task.originalRequest?.url?.lastPathComponent ?? task.currentRequest?.url?.lastPathComponent
    }

    private func stateOnDisk() -> DownloadState {
        let size = (try? FileManager.default.attributesOfItem(atPath: file.path)[.size] as? NSNumber)?.int64Value
        if size == model.bytes { return .ready }
        if size != nil { _ = unlink(file.path) }
        return FileManager.default.fileExists(atPath: resumeFile.path) ? .stopped : .notStarted
    }

    /// Whether a model's file is on this iPhone, whole.
    nonisolated static func isHere(_ m: SmallModel) -> Bool {
        let size = (try? FileManager.default.attributesOfItem(atPath: folder.appendingPathComponent(m.file).path)[.size] as? NSNumber)?.int64Value
        return size == m.bytes
    }

    /// Switches to another model: a download under way for the one before stops, keeping what came so it can
    /// resume, and the new one stands as its file does. Nothing is downloaded until `start`.
    func select(_ other: SmallModel) {
        guard other != model else { return }
        if case .downloading = state { cancel() } else if state == .waitingForWiFi { cancel() }
        model = other
        UserDefaults.standard.set(other.file, forKey: Self.choiceKey)
        state = stateOnDisk()
    }

    /// Clean up only completed earlier models, and only while the saved
    /// selection is still the ready file. Keep resumable transfers intact.
    func keepOnly(_ active: SmallModel) {
        Task {
            let old = await Task.detached(priority: .utility) {
                try? AskModelFiles.superseded(in: Self.folder, keeping: active.file, bytes: active.bytes)
            }.value
            guard model == active, state == .ready else { return }
            for url in old ?? [] {
                // Never recursively remove a directory in place of a file.
                _ = unlink(url.path)
            }
        }
    }

    /// The address the model files are at, from the build setting or the launch argument.
    nonisolated static var baseURL: URL? {
        var text = (Bundle.main.object(forInfoDictionaryKey: "HFModelBaseURL") as? String).flatMap { $0.isEmpty ? nil : $0 }
        #if DEBUG
        if AppleChannel.current.independent == nil {
            text = text ?? UserDefaults.standard.string(forKey: "HFModelBaseURL")
        }
        #endif
        // https only: the model is code the phone runs; it's checked against its checksum too.
        guard let text, let url = URL(string: text), url.scheme == "https", url.host != nil else { return nil }
        return url
    }

    /// Resolved HTTPS download URL for `model`: its direct catalog URL (e.g. Hugging Face) when present,
    /// otherwise `HFModelBaseURL/<file>` (Cloudflare R2).
    nonisolated static func downloadURL(for model: SmallModel) -> URL? {
        if let direct = model.directURL { return direct }
        return baseURL?.appendingPathComponent(model.file)
    }

    /// Whether `model` has a valid HTTPS download URL in this build.
    nonisolated static func isAvailable(for model: SmallModel) -> Bool {
        downloadURL(for: model) != nil
    }

    /// Whether this build has an address to download at least one model on this platform.
    nonisolated static var available: Bool {
        baseURL != nil || SmallModel.platformModels.contains { $0.directURL != nil }
    }

    /// Starts or resumes the download, on Wi-Fi only unless `mobileData`.
    func start(mobileData: Bool = false) {
        guard state != .ready, let targetURL = Self.downloadURL(for: model) else { return }
        cancelledOnPurpose = false
        mobileDataAllowed = mobileData
        let needed = model.bytes + Self.spareBytes
        if let free = Self.freeSpace(), free < needed {
            state = .notEnoughSpace(needed: needed, free: free)
            return
        }
        let target = model.file
        session.getAllTasks { [weak self] tasks in
            Task { @MainActor in
                guard let self, target == self.model.file, !self.cancelledOnPurpose else { return }
                let waiting = tasks.compactMap { $0 as? URLSessionDownloadTask }.filter {
                    Self.fileName(of: $0) == target && ($0.state == .running || $0.state == .suspended)
                }
                // A download already under way (perhaps waiting for the connection to come back) carries on as it
                // is, unless mobile data is now allowed and it was made without: then it hands over what came so far.
                if let task = waiting.first, task.originalRequest?.allowsCellularAccess == mobileData || !mobileData {
                    task.resume()
                    self.state = (self.onMobileDataOnly && !mobileData) ? .waitingForWiFi : .downloading(done: task.countOfBytesReceived, total: self.model.bytes)
                    return
                }
                for t in waiting {
                    let tCellular = t.originalRequest?.allowsCellularAccess == true
                    let resume = self.resumeFile
                    if let data = await t.cancelByProducingResumeData() {
                        try? data.write(to: resume, options: .atomic)
                        guard self.model.file == target else { return }
                        self.resumeAllowsCellular = tCellular
                    }
                    guard self.model.file == target, !self.cancelledOnPurpose else { return }
                }
                let task: URLSessionDownloadTask
                // A `.resume` blob embeds its original URLRequest's `allowsCellularAccess` flag: if the user
                // explicitly switched to mobile data after starting on Wi-Fi only, discard the Wi-Fi-only blob
                // so the new download actually uses cellular instead of stalling on waitingForWiFi.
                if let data = try? Data(contentsOf: self.resumeFile), !mobileData || self.resumeAllowsCellular {
                    task = self.session.downloadTask(withResumeData: data)
                    _ = unlink(self.resumeFile.path)
                } else {
                    _ = unlink(self.resumeFile.path)
                    var request = URLRequest(url: targetURL)
                    request.allowsCellularAccess = mobileData
                    // Low Data Mode and a hotspot count as mobile data: only when asked.
                    request.allowsConstrainedNetworkAccess = mobileData
                    request.allowsExpensiveNetworkAccess = mobileData
                    task = self.session.downloadTask(with: request)
                    self.resumeAllowsCellular = mobileData
                }
                task.taskDescription = self.model.file
                task.countOfBytesClientExpectsToReceive = self.model.bytes
                task.resume()
                self.state = (self.onMobileDataOnly && !mobileData) ? .waitingForWiFi : .downloading(done: 0, total: self.model.bytes)
            }
        }
    }

    /// Cancels the download, keeping what came so far so it can resume.
    func cancel(keepingPart: Bool = true) {
        cancelledOnPurpose = true
        let resume = resumeFile
        let target = model.file
        session.getAllTasks { tasks in
            for t in tasks where Self.fileName(of: t) == target {
                guard keepingPart else { t.cancel(); continue }
                (t as? URLSessionDownloadTask)?.cancel(byProducingResumeData: { data in
                    guard let data else { return }
                    try? data.write(to: resume)
                })
            }
        }
        state = .notStarted
    }

    /// Removes the model from this iPhone (Settings' Remove download).
    func remove() {
        cancel(keepingPart: false)
        for name in [model.file, model.file + ".resume", model.file + ".checking"] {
            _ = unlink(Self.folder.appendingPathComponent(name).path)
        }
        state = .notStarted
    }

    /// The model wouldn't load: is the file what it should be? Read through once more against its checksum; if
    /// it isn't, it's thrown away and Download is offered again. True when the file checks out.
    func recheck() async -> Bool {
        guard state == .ready else { return false }
        state = .checking
        let file = file, want = model.sha256
        let ok = await Task.detached(priority: .userInitiated) { Self.sha256(of: file) == want }.value
        guard self.file == file, state == .checking else { return false }
        if !ok { _ = unlink(file.path) }
        state = ok ? .ready : .damaged
        return ok
    }

    /// Waits for iOS to finish handing over a download that ran with the app closed (the app's scene calls it).
    func finishBackgroundEvents() async {
        await withCheckedContinuation { done in
            if let earlier = backgroundEventsDone { earlier.resume() }
            backgroundEventsDone = done
        }
    }

    func backgroundEventsFinished() {
        backgroundEventsDone?.resume()
        backgroundEventsDone = nil
    }

    // MARK: From the session

    func progressed(done: Int64, total: Int64, file: String?) {
        guard file == model.file, state != .checking, state != .ready, state != .notStarted else { return }
        guard Date.now.timeIntervalSince(lastProgress) >= 0.5 else { return }
        lastProgress = .now
        state = .downloading(done: done, total: total > 0 ? total : model.bytes)
    }

    /// The file has come; it was moved out of the system's temporary place before this was called.
    func arrived(at checking: URL) {
        // A file for a model no longer chosen (it finished as another was picked) isn't kept.
        guard !cancelledOnPurpose, checking.lastPathComponent == model.file + ".checking" else {
            _ = unlink(checking.path)
            return
        }
        state = .checking
        let target = model
        let final = file
        Task {
            let ok = await Task.detached(priority: .utility) {
                Self.sha256(of: checking) == target.sha256
            }.value
            guard model == target, state == .checking else {
                if model != target { _ = unlink(checking.path) }
                return
            }
            guard ok else {
                _ = unlink(checking.path)
                state = .damaged
                return
            }
            // A failed install (for example a full volume) must not retire
            // the earlier model or advertise this download as ready.
            guard rename(checking.path, final.path) == 0 else {
                state = .stopped
                return
            }
            var values = URLResourceValues()
            values.isExcludedFromBackup = true
            var f = final
            try? f.setResourceValues(values)
            state = .ready
        }
    }

    func failed(resumeData: Data?, file name: String? = nil) {
        if let name, name != model.file {
            if let resumeData { try? resumeData.write(to: Self.folder.appendingPathComponent(name + ".resume")) }
            return
        }
        // Cancelled by the person: its part is kept for when they start again, and the screen stays as Cancel left it.
        // cancel(keepingPart:) owns any resume data for a deliberate stop.
        if cancelledOnPurpose || state == .ready { return }
        if let resumeData {
            try? resumeData.write(to: resumeFile)
            state = .stopped
        } else if state != .notStarted {
            state = .stopped
        }
    }

    private func pathChanged(mobileOnly: Bool) {
        onMobileDataOnly = mobileOnly
        switch state {
        case .downloading where mobileOnly && !mobileDataAllowed: state = .waitingForWiFi
        case .waitingForWiFi where !mobileOnly: state = .downloading(done: 0, total: model.bytes)
        default: break
        }
    }

    private func prepareFolder() {
        var folder = Self.folder
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? folder.setResourceValues(values)
    }

    nonisolated static func freeSpace() -> Int64? {
        let values = try? folder.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey])
        return values?.volumeAvailableCapacityForImportantUsage
    }

    /// The file's SHA-256, read a megabyte at a time.
    nonisolated static func sha256(of url: URL) -> String? {
        guard let handle = try? FileHandle(forReadingFrom: url) else { return nil }
        defer { try? handle.close() }
        var hash = SHA256()
        do {
            // `read(upToCount:)` gives nil, or an empty chunk, at the end of the file.
            while let chunk = try handle.read(upToCount: 1 << 20), !chunk.isEmpty {
                hash.update(data: chunk)
            }
        } catch {
            return nil
        }
        return hash.finalize().map { String(format: "%02x", $0) }.joined()
    }
}

/// The session's delegate: hands what happens to the downloader on the main actor. The finished file is moved
/// out of the system's temporary place before returning, as URLSession requires.
private final class DownloadRelay: NSObject, URLSessionDownloadDelegate, @unchecked Sendable {
    weak var owner: ModelDownloader?

    /// When progress was last passed on, so the main thread hears of it at most twice a second.
    private let lastSent = OSAllocatedUnfairLock(initialState: Date.distantPast)

    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didWriteData bytesWritten: Int64, totalBytesWritten: Int64, totalBytesExpectedToWrite: Int64) {
        let send = lastSent.withLock { last in
            guard Date.now.timeIntervalSince(last) >= 0.5 else { return false }
            last = .now
            return true
        }
        guard send else { return }
        let name = ModelDownloader.fileName(of: downloadTask)
        Task { @MainActor [weak owner] in owner?.progressed(done: totalBytesWritten, total: totalBytesExpectedToWrite, file: name) }
    }

    func urlSession(_ session: URLSession, downloadTask: URLSessionDownloadTask, didFinishDownloadingTo location: URL) {
        let status = (downloadTask.response as? HTTPURLResponse)?.statusCode ?? 200
        guard let name = ModelDownloader.fileName(of: downloadTask) else { return }
        guard (200..<300).contains(status) else {
            Task { @MainActor [weak owner] in owner?.failed(resumeData: nil, file: name) }
            return
        }
        let checking = ModelDownloader.folder.appendingPathComponent(name + ".checking")
        _ = unlink(checking.path)
        do {
            try FileManager.default.moveItem(at: location, to: checking)
            Task { @MainActor [weak owner] in owner?.arrived(at: checking) }
        } catch {
            Task { @MainActor [weak owner] in owner?.failed(resumeData: nil, file: name) }
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        guard let error else { return }
        let ns = error as NSError
        // Cancelled on purpose: nothing to say.
        if ns.domain == NSURLErrorDomain && ns.code == NSURLErrorCancelled && ns.userInfo[NSURLSessionDownloadTaskResumeData] == nil { return }
        let data = ns.userInfo[NSURLSessionDownloadTaskResumeData] as? Data
        guard let name = ModelDownloader.fileName(of: task) else { return }
        Task { @MainActor [weak owner] in owner?.failed(resumeData: data, file: name) }
    }

    func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
        Task { @MainActor [weak owner] in owner?.backgroundEventsFinished() }
    }
}
