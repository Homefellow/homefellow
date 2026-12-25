import Foundation
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

// Waking (formats section 18; wake/README.md): the phone registers its push token with the wake relay and gets back
// a wake address, which it gives its mailbox; when the mailbox stores something for the household it rings that
// address and the relay sends one empty background push; the app collects, then tells the system it's done.
//
// Optional push setup for the selected build
// - The Push Notifications capability (`aps-environment` in the entitlements, push on the App ID). The app's
//   Info.plist already has `remote-notification` among its background modes, so a content-available push wakes it.
// - HFWakeRelay in Info.plist. With an empty address the app skips registration.
// - An APNs key for the relay.

@MainActor
final class Waking: NSObject {
    static let shared = Waking()

    /// The relay to register with, from the build (empty or missing: waking is off).
    var relay: URL? {
        guard let s = Bundle.main.object(forInfoDictionaryKey: "HFWakeRelay") as? String, !s.isEmpty else { return nil }
        return URL(string: s)
    }

    /// The wake address the relay gave, kept to renew with.
    var address: String? {
        get { UserDefaults.standard.string(forKey: "wake.address") }
        set { UserDefaults.standard.set(newValue, forKey: "wake.address") }
    }

    /// When this token was last renewed and confirmed stored at the mailbox (throttled to once every 24h).
    private var lastRenewedAt: Date? {
        get { UserDefaults.standard.object(forKey: "wake.lastRenewedAt") as? Date }
        set { UserDefaults.standard.set(newValue, forKey: "wake.lastRenewedAt") }
    }

    private var lastTokenHex: String? {
        get { UserDefaults.standard.string(forKey: "wake.lastTokenHex") }
        set { UserDefaults.standard.set(newValue, forKey: "wake.lastTokenHex") }
    }

    private var confirmedAddress: String? {
        get { UserDefaults.standard.string(forKey: "wake.confirmedAddress") }
        set { UserDefaults.standard.set(newValue, forKey: "wake.confirmedAddress") }
    }

    private static let renewalInterval: TimeInterval = 24 * 60 * 60

    /// Asks the system for a push token, if there's a relay. The token comes back to the app delegate.
    func start() {
        guard relay != nil else { return }
        #if canImport(UIKit)
        UIApplication.shared.registerForRemoteNotifications()
        #elseif canImport(AppKit)
        NSApplication.shared.registerForRemoteNotifications()
        #endif
    }

    /// The system gave a token: register it (renewing the address kept, at most once every 24h once confirmed
    /// stored at the mailbox), then give the address to the mailbox.
    func gotToken(_ token: Data, store: HomeStore) async {
        guard let relay else { return }
        let hex = token.hex
        if let current = address,
           confirmedAddress == current,
           lastTokenHex == hex,
           let renewed = lastRenewedAt,
           Date.now.timeIntervalSince(renewed) < Self.renewalInterval {
            return
        }
        do {
            let addr = try await Self.register(relay: relay, token: token, current: address, sandbox: Self.isSandbox)
            address = addr
            if await Self.giveToMailbox(addr, store: store) {
                lastTokenHex = hex
                confirmedAddress = addr
                lastRenewedAt = Date.now
            }
        } catch {
            NSLog("Homefellow waking: %@", String(describing: error))
        }
    }

    #if canImport(UIKit)
    /// A background push: collect, then say whether anything came.
    func woken(store: HomeStore) async -> UIBackgroundFetchResult {
        let before = store.revision
        await store.syncNow()
        return store.revision == before ? .noData : .newData
    }
    #endif

    /// Whether this build's push tokens are Apple's sandbox ones. The build says which, as its signing does
    /// (`HFPushEnvironment`, from `aps-environment`): a device test build is Release yet signed for development, so
    /// it gets sandbox tokens. A build that doesn't say: sandbox when run from Xcode, production otherwise.
    static var isSandbox: Bool { sandbox(pushEnvironment: Bundle.main.object(forInfoDictionaryKey: "HFPushEnvironment") as? String) }

    static func sandbox(pushEnvironment: String?) -> Bool {
        switch pushEnvironment {
        case "development": return true
        case "production": return false
        default:
            #if DEBUG
            return true
            #else
            return false
            #endif
        }
    }

    /// Dedicated ephemeral session that refuses HTTP redirects so push tokens and wake IDs are never
    /// forwarded to another host.
    private nonisolated static let session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 15
        config.timeoutIntervalForResource = 30
        return URLSession(configuration: config, delegate: WakingNoRedirectDelegate(), delegateQueue: nil)
    }()

    /// The relay's register request and its answer (wake/README.md): the token as 64 hex.
    static func registerBody(token: Data, current: String?, sandbox: Bool, topic: String) -> [String: Any] {
        var body: [String: Any] = ["push": ["platform": "apns", "token": token.hex, "environment": sandbox ? "sandbox" : "production", "topic": topic]]
        if let current { body["current"] = current }
        return body
    }

    static func unregisterBody(wake: String, tokenHex: String, sandbox: Bool, topic: String) -> [String: Any] {
        [
            "wake": wake,
            "push": [
                "platform": "apns",
                "token": tokenHex,
                "environment": sandbox ? "sandbox" : "production",
                "topic": topic,
            ],
        ]
    }

    static func register(relay: URL, token: Data, current: String?, sandbox: Bool) async throws -> String {
        var r = URLRequest(url: relay.appendingPathComponent("v1/register"))
        r.httpMethod = "POST"
        r.setValue("application/json", forHTTPHeaderField: "Content-Type")
        r.httpBody = try JSONSerialization.data(withJSONObject: registerBody(token: token, current: current, sandbox: sandbox,
                                                                            topic: Bundle.main.bundleIdentifier ?? "org.homefellow.app"))
        let (data, response) = try await session.data(for: r)
        guard (response as? HTTPURLResponse)?.statusCode == 200,
              let wake = ((try? JSONSerialization.jsonObject(with: data)) as? [String: Any])?["wake"] as? String else {
            throw URLError(.badServerResponse)
        }
        return wake
    }

    /// Best-effort `/v1/unregister` on forget/removal, clearing local wake state so a forgotten device stops
    /// receiving pushes from the relay.
    func unregister() async {
        let currentAddress = address
        let tokenHex = lastTokenHex
        address = nil
        confirmedAddress = nil
        lastRenewedAt = nil
        guard let relay, let currentAddress, let tokenHex, !tokenHex.isEmpty else { return }
        var r = URLRequest(url: relay.appendingPathComponent("v1/unregister"))
        r.httpMethod = "POST"
        r.setValue("application/json", forHTTPHeaderField: "Content-Type")
        r.httpBody = try? JSONSerialization.data(
            withJSONObject: Self.unregisterBody(
                wake: currentAddress,
                tokenHex: tokenHex,
                sandbox: Self.isSandbox,
                topic: Bundle.main.bundleIdentifier ?? "org.homefellow.app"
            )
        )
        _ = try? await Self.session.data(for: r)
    }

    /// Gives the mailbox this phone's wake address (the core keeps it, and sends it again after joining another
    /// household or changing mailbox). Returns `true` once the mailbox accepted and stored it.
    @discardableResult
    static func giveToMailbox(_ address: String, store: HomeStore) async -> Bool {
        guard store.phase == .member else { return false }
        do {
            _ = try await store.read { try await $0.setWake(address: address) }
            return true
        } catch {
            NSLog("Homefellow waking: the mailbox didn't take the wake address: %@", String(describing: error))
            return false
        }
    }
}

private final class WakingNoRedirectDelegate: NSObject, URLSessionTaskDelegate, Sendable {
    func urlSession(
        _ session: URLSession,
        task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping (URLRequest?) -> Void
    ) {
        completionHandler(nil)
    }
}

#if canImport(UIKit)
/// The app delegate's part of waking: the token, and a background push.
final class WakingDelegate: NSObject, UIApplicationDelegate {
    @MainActor static var store: HomeStore?

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
        Task { @MainActor in
            guard let store = Self.store else { return }
            await Waking.shared.gotToken(token, store: store)
        }
    }

    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        // Without push, the app catches up on foreground launch.
        NSLog("Homefellow waking: no push: %@", error.localizedDescription)
    }

    @MainActor
    static func receivePush() async -> UIBackgroundFetchResult {
        guard let store else { return .noData }
        return await Waking.shared.woken(store: store)
    }
}
#endif
