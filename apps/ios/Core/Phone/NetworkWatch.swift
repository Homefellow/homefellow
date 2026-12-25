import Combine
import Foundation
import Network

// The phone's own view of its network: when a path comes back, the store tries sending at once rather than
// waiting out its backoff.

/// Publishes once each time the network comes back after being away.
final class NetworkWatch: @unchecked Sendable {
    static let shared = NetworkWatch()
    /// Fires on the main queue when a usable path returns.
    let cameBack = PassthroughSubject<Void, Never>()
    private let monitor = NWPathMonitor()
    private var wasAway = false

    private init() {
        monitor.pathUpdateHandler = { [weak self] path in
            guard let self else { return }
            let up = path.status == .satisfied
            if up && self.wasAway { DispatchQueue.main.async { self.cameBack.send() } }
            self.wasAway = !up
        }
        monitor.start(queue: DispatchQueue(label: "org.homefellow.app.network"))
    }
}
