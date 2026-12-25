import Foundation

// The link Sam sends Jo, and the code she scans (docs/app.md sections 5 and 7). It carries the core's invite text
// and nothing else: the mailbox's address, the household's id and the one-time code (docs/formats.md section 9).
// Who Jo is gets asked once her phone has brought the household in.

struct InviteLink: Hashable, Sendable {
    /// The core's invite text: `hf1-<household>-<code>-<address>`.
    let invite: String

    static let scheme = AppleChannel.current.scheme
    static let host = "join"
    /// Longest text read as a link or an invite: anything longer isn't one.
    static let longest = 8192

    init(invite: String) { self.invite = invite }

    /// Reads a link (`homefellow://join?invite=…` or `https://homefellow.org/join#hf1-…` / `?invite=…`) or
    /// the core's invite text on its own, from inside whatever was pasted with it; nil for anything else, so
    /// "That isn't a Homefellow invite." can be said before asking the mailbox. A link's other parts (an older
    /// link carried the household's name and people) are ignored.
    init?(_ text: String, channel: AppleChannel = .current) {
        let text = text.trimmed
        guard !text.isEmpty, text.count <= Self.longest else { return nil }
        if text.contains(where: \.isWhitespace) {
            let pieces = text.split(whereSeparator: \.isWhitespace).map(String.init)
            let candidates = pieces.filter {
                let lower = $0.lowercased()
                let web = channel.webHost.map { lower.hasPrefix("https://\($0)/join") || lower.hasPrefix("https://\($0):443/join") }
                return lower.hasPrefix("\(channel.scheme)://") || web == true
                    || Self.looksLikeInvite($0, channel: channel)
            }
            guard candidates.count == 1, let found = candidates.first, let link = InviteLink(found, channel: channel) else { return nil }
            self = link
            return
        }
        if Self.looksLikeInvite(text, channel: channel) {
            invite = text
            return
        }
        guard let parts = URLComponents(string: text), let scheme = parts.scheme?.lowercased(),
              parts.user == nil, parts.password == nil else { return nil }
        let codes = (parts.queryItems ?? []).filter { $0.name == "invite" }
        let fragment = parts.fragment ?? ""
        if scheme == channel.scheme, parts.percentEncodedHost?.lowercased() == Self.host {
            guard parts.port == nil, parts.percentEncodedPath == "" || parts.percentEncodedPath == "/",
                  fragment.isEmpty else { return nil }
        } else if let webHost = channel.webHost, scheme == "https", parts.percentEncodedHost?.lowercased() == webHost {
            guard parts.port == nil || parts.port == 443,
                  parts.percentEncodedPath == "/join" || parts.percentEncodedPath == "/join/" else { return nil }
        } else {
            return nil
        }
        // One value, even when the link contains legacy household or person fields.
        guard codes.count + (fragment.isEmpty ? 0 : 1) == 1,
              let code = fragment.isEmpty ? codes.first?.value : fragment,
              Self.looksLikeInvite(code, channel: channel) else { return nil }
        invite = code
    }

    /// The link to send, and to draw as the code to scan: the invite and nothing more.
    var url: URL {
        var parts = URLComponents()
        parts.scheme = Self.scheme
        parts.host = Self.host
        parts.queryItems = [URLQueryItem(name: "invite", value: invite)]
        return parts.url ?? URL(string: "\(Self.scheme)://\(Self.host)")!
    }

    /// The core's own shape for an invite: four parts, the first `hf1`. The core checks the rest.
    private static func looksLikeInvite(_ text: String, channel: AppleChannel) -> Bool {
        guard text.allSatisfy(\.isASCII), channel.allowsInvite(text) else { return false }
        let parts = text.lowercased().split(separator: "-", omittingEmptySubsequences: false)
        return parts.count == 4 && parts[0] == "hf1" && parts.dropFirst().allSatisfy { !$0.isEmpty && $0.allSatisfy(\.isLetterOrDigitASCII) }
    }
}

extension Character {
    /// a to z, A to Z, 0 to 9, and nothing else.
    var isLetterOrDigitASCII: Bool { isASCII && (isLetter || isNumber) }
}
