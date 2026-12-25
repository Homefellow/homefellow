import Foundation

// Live mailbox watch (`GET /v1/watch` WebSocket Hibernation): keeps one lightweight WebSocket open to the
// household's mailbox so changes from other family devices arrive in <200 ms without 20-second polling.
//
// Security & compatibility invariants:
// - Household ID travels in `Homefellow-Household` (signed header), never in the URL.
// - Calls `core.watchAuth()` fresh on every connect attempt (single-use nonce + current ClockOffset).
// - Enforces `wss://` in release builds and refuses all HTTP redirects (matching `URLSessionTransport`).
// - Treats `401`/`403`/`409` as auth/clock errors (runs one HTTP `syncNow()` and retries once).
// - Treats any other non-101 handshake (including `400` from older/self-hosted servers) as "no watch here"
//   for this session, falling back silently to adaptive polling.
// - Stops reconnecting on close code `4003` (removed, after one sync) or `4004` (replaced by newer socket).
// - Sends text `"ping"` every 50 s (auto-answered `"pong"` by Cloudflare's edge without waking the DO).

enum MailboxWatchState: Equatable, Sendable {
    case disconnected
    case connected
    case unsupported
}

@MainActor
final class MailboxWatch {
    private let fetchAuth: @Sendable () async throws -> WatchAuth
    private let onPoke: @MainActor () -> Void
    private let onAuthFailure: @MainActor () async -> Void
    private let onStateChange: @MainActor (MailboxWatchState) -> Void

    private var active = false
    private var state: MailboxWatchState = .disconnected
    private var runner: Task<Void, Never>?
    private var pingTask: Task<Void, Never>?
    private var activeTask: URLSessionWebSocketTask?
    private var authRetries = 0
    private var backoffSeconds: Double = 0
    private var stoppedPermanently = false

    private let delegate = WatchSessionDelegate()
    private lazy var session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 20
        config.waitsForConnectivity = false
        return URLSession(configuration: config, delegate: delegate, delegateQueue: nil)
    }()

    init(
        fetchAuth: @escaping @Sendable () async throws -> WatchAuth,
        onPoke: @escaping @MainActor () -> Void,
        onAuthFailure: @escaping @MainActor () async -> Void,
        onStateChange: @escaping @MainActor (MailboxWatchState) -> Void
    ) {
        self.fetchAuth = fetchAuth
        self.onPoke = onPoke
        self.onAuthFailure = onAuthFailure
        self.onStateChange = onStateChange
    }

    /// Starts (or keeps running) the live watch loop. Safe to call repeatedly.
    func start() {
        guard !stoppedPermanently, state != .unsupported else { return }
        if active { return }
        active = true
        backoffSeconds = 0
        authRetries = 0
        scheduleLoop(immediate: true)
    }

    /// Disconnects cleanly (e.g., iOS entering background or leaving `.member`).
    func stop() {
        active = false
        runner?.cancel()
        runner = nil
        pingTask?.cancel()
        pingTask = nil
        activeTask?.cancel(with: .normalClosure, reason: nil)
        activeTask = nil
        if state == .connected {
            updateState(.disconnected)
        }
    }

    /// Resets session-level flags (e.g., after signing into a new household or switching mailbox).
    func reset() {
        stop()
        stoppedPermanently = false
        updateState(.disconnected)
    }

    /// Network path returned: drop any stalled backoff and connect at once if active.
    func networkCameBack() {
        guard active, !stoppedPermanently, state != .unsupported, state != .connected else { return }
        backoffSeconds = 0
        runner?.cancel()
        runner = nil
        scheduleLoop(immediate: true)
    }

    private func updateState(_ next: MailboxWatchState) {
        guard state != next else { return }
        state = next
        onStateChange(next)
    }

    private func scheduleLoop(immediate: Bool) {
        runner?.cancel()
        runner = Task { @MainActor [weak self] in
            if !immediate {
                guard let self else { return }
                let delay = self.nextReconnectDelay()
                try? await Task.sleep(for: .milliseconds(Int(delay * 1000)))
            }
            while !Task.isCancelled {
                guard let self, self.active, !self.stoppedPermanently, self.state != .unsupported else { return }
                let outcome = await self.connectOnce()
                guard !Task.isCancelled, self.active else { return }
                switch outcome {
                case .unsupported:
                    self.updateState(.unsupported)
                    return
                case .stoppedPermanently:
                    self.stoppedPermanently = true
                    self.updateState(.disconnected)
                    return
                case .authRetry:
                    await self.onAuthFailure()
                    guard !Task.isCancelled, self.active else { return }
                    self.authRetries += 1
                    let pause: Duration = self.authRetries <= 2 ? .seconds(3) : .seconds(60)
                    try? await Task.sleep(for: pause)
                case .reconnect:
                    let delay = self.nextReconnectDelay()
                    try? await Task.sleep(for: .milliseconds(Int(delay * 1000)))
                }
            }
        }
    }

    private func nextReconnectDelay() -> Double {
        if backoffSeconds <= 0 {
            // 0–30 s random jitter on first drop prevents deploy thundering herds.
            backoffSeconds = 4
            return Double.random(in: 0...30)
        }
        let d = backoffSeconds
        backoffSeconds = min(backoffSeconds * 2, 60)
        return d
    }

    private enum ConnectOutcome {
        case reconnect
        case authRetry
        case unsupported
        case stoppedPermanently
    }

    private func connectOnce() async -> ConnectOutcome {
        let auth: WatchAuth
        do {
            auth = try await fetchAuth()
        } catch {
            return .reconnect
        }
        guard let url = URL(string: auth.url), AppleChannel.current.allowsRequest(url) else { return .unsupported }
        #if DEBUG
        guard url.scheme == "wss" || url.scheme == "ws" else { return .unsupported }
        #else
        guard url.scheme == "wss" else { return .unsupported }
        #endif

        var request = URLRequest(url: url)
        for (name, value) in auth.headers {
            request.setValue(value, forHTTPHeaderField: name)
        }

        let task = session.webSocketTask(with: request)
        activeTask = task

        let opened: Result<Void, WatchOpenError> = await withCheckedContinuation { cont in
            delegate.register(taskID: task.taskIdentifier, onOpen: {
                cont.resume(returning: .success(()))
            }, onClose: { code in
                cont.resume(returning: .failure(.closed(code)))
            }, onComplete: { status, error in
                if let status, status != 101 {
                    cont.resume(returning: .failure(.httpStatus(status)))
                } else {
                    cont.resume(returning: .failure(.transport(error)))
                }
            })
            task.resume()
        }

        switch opened {
        case .failure(.httpStatus(let code)):
            cleanupTask(task)
            if code == 401 || code == 403 || code == 409 {
                return .authRetry
            }
            // Transient server errors (503 maintenance/deploy, 5xx) and 429 rate limits back off and retry
            // instead of latching live watch off for the entire session.
            if code == 429 || (500...599).contains(code) {
                return .reconnect
            }
            // Non-retryable 4xx (including 400/404 from older/self-hosted servers or 426 upgrade required)
            // disables WS for this session and falls back to HTTP sync.
            return .unsupported
        case .failure(.closed(let code)):
            cleanupTask(task)
            return handleCloseCode(code)
        case .failure(.transport):
            cleanupTask(task)
            return .reconnect
        case .success:
            break
        }

        backoffSeconds = 0
        authRetries = 0
        updateState(.connected)
        // Close any connect-time race cleanly.
        onPoke()
        startPings(for: task)

        let closeCode = await receiveLoop(task: task)
        pingTask?.cancel()
        pingTask = nil
        cleanupTask(task)
        updateState(.disconnected)
        return handleCloseCode(closeCode)
    }

    private func handleCloseCode(_ code: Int?) -> ConnectOutcome {
        guard let code else { return .reconnect }
        if code == 4003 {
            // Device removed: run one sync to confirm and stop reconnecting.
            onPoke()
            return .stoppedPermanently
        }
        if code == 4004 {
            // Replaced by a newer socket for the same device: stop reconnecting to avoid eviction loops.
            return .stoppedPermanently
        }
        return .reconnect
    }

    private func startPings(for task: URLSessionWebSocketTask) {
        pingTask?.cancel()
        pingTask = Task { @MainActor [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(50))
                guard !Task.isCancelled, let self, self.activeTask === task else { return }
                do {
                    try await task.send(.string("ping"))
                } catch {
                    task.cancel(with: .goingAway, reason: nil)
                    return
                }
            }
        }
    }

    private func receiveLoop(task: URLSessionWebSocketTask) async -> Int? {
        while !Task.isCancelled && active {
            do {
                let message = try await task.receive()
                if case .string(let text) = message, text == "poke" {
                    onPoke()
                }
            } catch {
                let code = task.closeCode.rawValue
                return code > 0 ? code : delegate.takeCloseCode(taskID: task.taskIdentifier)
            }
        }
        return nil
    }

    private func cleanupTask(_ task: URLSessionWebSocketTask) {
        delegate.unregister(taskID: task.taskIdentifier)
        if activeTask === task {
            activeTask = nil
        }
        task.cancel(with: .normalClosure, reason: nil)
    }
}

private enum WatchOpenError: Error {
    case httpStatus(Int)
    case closed(Int?)
    case transport(Error?)
}

/// Thread-safe URLSession delegate that enforces no redirects and reports handshake open/HTTP-status/close.
private final class WatchSessionDelegate: NSObject, URLSessionWebSocketDelegate, URLSessionTaskDelegate, @unchecked Sendable {
    private struct Callbacks {
        var onOpen: (() -> Void)?
        var onClose: ((Int?) -> Void)?
        var onComplete: ((Int?, Error?) -> Void)?
        var resolved = false
        var closeCode: Int?
    }

    private let lock = NSLock()
    private var entries: [Int: Callbacks] = [:]

    func register(
        taskID: Int,
        onOpen: @escaping () -> Void,
        onClose: @escaping (Int?) -> Void,
        onComplete: @escaping (Int?, Error?) -> Void
    ) {
        lock.withLock {
            entries[taskID] = Callbacks(onOpen: onOpen, onClose: onClose, onComplete: onComplete)
        }
    }

    func unregister(taskID: Int) {
        lock.withLock { entries[taskID] = nil }
    }

    func takeCloseCode(taskID: Int) -> Int? {
        lock.withLock { entries[taskID]?.closeCode }
    }

    func urlSession(_ session: URLSession, webSocketTask: URLSessionWebSocketTask, didOpenWithProtocol protocol: String?) {
        let cb: (() -> Void)? = lock.withLock {
            guard var entry = entries[webSocketTask.taskIdentifier], !entry.resolved else { return nil }
            entry.resolved = true
            let fn = entry.onOpen
            entry.onOpen = nil
            entries[webSocketTask.taskIdentifier] = entry
            return fn
        }
        cb?()
    }

    func urlSession(_ session: URLSession, webSocketTask: URLSessionWebSocketTask, didCloseWith closeCode: URLSessionWebSocketTask.CloseCode, reason: Data?) {
        let code = closeCode.rawValue > 0 ? closeCode.rawValue : nil
        let cb: ((Int?) -> Void)? = lock.withLock {
            guard var entry = entries[webSocketTask.taskIdentifier] else { return nil }
            entry.closeCode = code
            if !entry.resolved {
                entry.resolved = true
                let fn = entry.onClose
                entry.onClose = nil
                entries[webSocketTask.taskIdentifier] = entry
                return fn
            }
            entries[webSocketTask.taskIdentifier] = entry
            return nil
        }
        cb?(code)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        let status = (task.response as? HTTPURLResponse)?.statusCode
        let cb: ((Int?, Error?) -> Void)? = lock.withLock {
            guard var entry = entries[task.taskIdentifier], !entry.resolved else { return nil }
            entry.resolved = true
            let fn = entry.onComplete
            entry.onComplete = nil
            entries[task.taskIdentifier] = entry
            return fn
        }
        cb?(status, error)
    }

    // Never follow HTTP redirects: following one could send signed watch headers to another host.
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void) {
        completionHandler(nil)
    }
}
