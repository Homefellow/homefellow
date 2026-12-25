import Foundation

/// A test app may use only its build's mailbox. Production keeps accepting self-hosted addresses.
/// Derive the namespace from the installed identity, never a label or launch argument.
struct AppleChannel: Sendable {
    /// Only set in the disposable source patch made by scripts/independent_native.py.
    struct Independent: Sendable {
        let bundleID: String
        let scheme: String
        let host: String
        let mailbox: String
        let relay: String
    }

    private static let build: Independent? = nil
    static let current = AppleChannel(
        bundleID: Bundle.main.bundleIdentifier ?? "",
        mailbox: Bundle.main.object(forInfoDictionaryKey: "HFMailboxAddress") as? String,
        independent: build
    )

    let independent: Independent?
    /// Dev and Nightly restrict capabilities as well as the mailbox.
    let isolated: Bool
    var restrictsMailbox: Bool { isolated || independent != nil }
    var webHost: String? { isolated ? nil : (independent?.host ?? "homefellow.org") }
    let scheme: String
    private let mailbox: String?

    init(bundleID: String, mailbox: String?, independent: Independent? = nil) {
        self.independent = independent
        if let independent {
            precondition(bundleID == independent.bundleID && mailbox == independent.mailbox)
            scheme = independent.scheme
            isolated = false
            self.mailbox = independent.mailbox
            return
        }
        switch bundleID {
        case "org.homefellow.app.dev": scheme = "homefellow-dev"
        case "org.homefellow.app.staging": scheme = "homefellow-staging"
        default: scheme = "homefellow"
        }
        isolated = scheme != "homefellow"
        self.mailbox = mailbox?.isEmpty == false ? mailbox : nil
    }

    func allowsMailbox(_ value: String?) -> Bool {
        !restrictsMailbox || (mailbox != nil && value == mailbox)
    }

    /// The fourth field of an hf1 invite is the hex-encoded mailbox address. Rust
    /// still checks the complete ticket. Compare before it spends an invite or saves keys.
    func allowsInvite(_ value: String?) -> Bool {
        guard restrictsMailbox else { return true }
        guard let mailbox, let value else { return false }
        let parts = value.trimmingCharacters(in: .whitespacesAndNewlines)
            .lowercased().split(separator: "-", omittingEmptySubsequences: false)
        return parts.count == 4 && parts[0] == "hf1"
            && parts[3] == mailbox.utf8.map { String(format: "%02x", $0) }.joined()
    }

    /// Check the authority again at the network boundary, including on reopen.
    func allowsRequest(_ url: URL) -> Bool {
        guard restrictsMailbox else { return true }
        guard let mailbox, let expected = URLComponents(string: mailbox),
              let actual = URLComponents(url: url, resolvingAgainstBaseURL: false),
              actual.user == nil, actual.password == nil, actual.fragment == nil,
              let host = actual.percentEncodedHost, host == expected.percentEncodedHost,
              actual.port == expected.port else { return false }
        switch expected.scheme {
        case "https": return actual.scheme == "https" || actual.scheme == "wss"
        case "http": return actual.scheme == "http" || actual.scheme == "ws"
        default: return false
        }
    }

    // The core's event IDs and URL format are shared across clients. Translate only at EventKit.
    private static let eventPrefix = "homefellow://event/"

    func eventURL(_ link: String) -> String {
        guard restrictsMailbox, link.hasPrefix(Self.eventPrefix) else { return link }
        return "\(scheme)://event/" + link.dropFirst(Self.eventPrefix.count)
    }

    func eventLink(_ url: String, busyOnly: Bool) -> String? {
        let prefix = "\(scheme)://event/"
        if url.hasPrefix(prefix) { return Self.eventPrefix + url.dropFirst(prefix.count) }
        if restrictsMailbox && url.hasPrefix(Self.eventPrefix) { return nil }
        return busyOnly ? nil : url
    }
}
