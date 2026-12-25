import Darwin
import Foundation

// The large Mac model waits for a click. Loading, memory pressure and
// changes from a separate Settings window are specific to this platform.
enum MacAskReady {
    /// The model made for this Mac is over the size that downloads by itself, and Keep Ask ready hasn't been turned on:
    /// the chat offers one Download (with A computer at home) where the phones say how the download is going.
    static func needsClick(keep: Bool, model: SmallModel) -> Bool {
        !keep && model.bytes > AskReady.autoDownloadLimitBytes
    }

    static func offer(_ model: SmallModel) -> String { "Run Ask privately on this Mac. Download once, \(model.sizeWords)." }
}

// MARK: Loading the model ahead, and letting it go (AskScreen.swift's warm and release, the Mac's way)

/// When there's room to load a model ahead of a question, and letting it go by itself: a Mac has no
/// background to go to, so the model on it is let go when macOS says memory is short, and when Homefellow has been
/// behind other apps for a while. The next question loads it again.
@MainActor
enum MacAskMemory {
    /// How long Homefellow may sit behind other apps before the model is let go.
    static let letGoAfterAway: TimeInterval = 10 * 60

    /// Memory macOS could give now: free, inactive and purgeable pages.
    nonisolated static func available() -> UInt64 {
        var stats = vm_statistics64_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<vm_statistics64_data_t>.size / MemoryLayout<integer_t>.size)
        let kr = withUnsafeMutablePointer(to: &stats) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { host_statistics64(mach_host_self(), HOST_VM_INFO64, $0, &count) }
        }
        guard kr == KERN_SUCCESS else { return 0 }
        let pages = UInt64(stats.free_count) + UInt64(stats.inactive_count) + UInt64(stats.purgeable_count)
        return pages * UInt64(vm_kernel_page_size)
    }

    /// Room for the model and a gigabyte for working beside it (the iPhone asks for as much again; a Mac's memory
    /// compressor and larger models make that too strict). Unknown (0) counts as room.
    nonisolated static func enoughMemory(for model: SmallModel, available: UInt64 = available()) -> Bool {
        available == 0 || Int64(clamping: available) > model.bytes + 1_000_000_000
    }

    /// Whether to load the model ahead now: a model chosen, not the home hub's chat, no download under way or being
    /// checked, and (on this Mac) room for it.
    nonisolated static func shouldWarm(model: AskModelChoice?, hub: Bool, state: DownloadState, enoughRoom: Bool) -> Bool {
        guard let model, !hub else { return false }
        switch state {
        case .downloading, .waitingForWiFi, .checking: return false
        default: break
        }
        return !model.isOnDevice || enoughRoom
    }

    private static var pressure: DispatchSourceMemoryPressure?
    private static var away: Task<Void, Never>?
    private static var observers: [NSObjectProtocol] = []

    /// Starts watching, once.
    static func start(_ store: HomeStore, busy: @escaping @MainActor () -> Bool) {
        guard pressure == nil else { return }
        let source = DispatchSource.makeMemoryPressureSource(eventMask: [.warning, .critical], queue: .main)
        source.setEventHandler {
            MainActor.assumeIsolated {
                guard !busy() else { return }
                Task { try? await store.read { try await $0.askReleaseModel() } }
            }
        }
        source.resume()
        pressure = source
        let center = NotificationCenter.default
        observers.append(center.addObserver(forName: NSNotification.Name("NSApplicationDidResignActiveNotification"), object: nil, queue: .main) { _ in
            MainActor.assumeIsolated {
                away?.cancel()
                away = Task { @MainActor in
                    try? await Task.sleep(for: .seconds(letGoAfterAway))
                    guard !Task.isCancelled, !busy() else { return }
                    _ = try? await store.read { try await $0.askReleaseModel() }
                }
            }
        })
        observers.append(center.addObserver(forName: PlatformApp.didBecomeActiveNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { away?.cancel(); away = nil }
        })
    }
}

extension MacAskSettings {
    /// Under Keep Ask ready, on a Mac whose model waits for a click: that it starts off (its size is said once, on
    /// the model's row).
    static func waitsForDownload(model: SmallModel) -> String? {
        model.bytes > AskReady.autoDownloadLimitBytes
            ? "On this Mac it's off until you choose Download." : nil
    }
}

// MARK: Ask's setting changed in the Settings window

extension Notification.Name {
    /// Ask's model was chosen, tested or forgotten in the Settings window (or For testing).
    static let askModelChanged = Notification.Name("org.homefellow.askModelChanged")
}

/// The Settings window is a window of its own: the iPhone re-reads Ask's setting when Ask uses closes over the chat;
/// on a Mac, every change to it says so, and the Ask place and an open Ask about sheet read it again at once (the
/// readiness line, a kept question, "Ask runs…" and the failure words follow).
enum MacAskSetting {
    @MainActor static func changed() { NotificationCenter.default.post(name: .askModelChanged, object: nil) }

    /// Settings' Ask offers the download in one row (its size and Download) while nothing is under way and Keep Ask
    /// ready is off.
    static func offersDownload(state: DownloadState, keep: Bool, available: Bool) -> Bool {
        guard available, !keep else { return false }
        switch state {
        case .notStarted, .stopped, .waitingForWiFi: return true
        default: return false
        }
    }

    /// Reads Ask's setting again into a chat: the iPhone's reloadModel (a kept question is answered if a model is
    /// there now).
    @MainActor static func reread(_ session: AskSession, _ store: HomeStore) async {
        await session.reloadModel(store)
    }

    /// Settings' "Download now on mobile data" (the iPhone's): while the model isn't here, Keep Ask ready is on and
    /// the Mac is on a hotspot, mobile data or Low Data Mode, where the download waits for Wi-Fi.
    static func offersMobileData(state: DownloadState, keep: Bool, network: AskNetwork) -> Bool {
        state != .ready && keep && (network == .mobileOnly || network == .lowData)
    }
}
