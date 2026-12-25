import Foundation

/// The question as it's sent: what it's about said first, so the model knows.
enum AskAbout {
    static func question(_ words: String, about: String?) -> String {
        guard let about, !words.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return words }
        return "About \(about): \(words)"
    }
}

/// The chat's own rules (AskChatView.swift).
enum AskChatRules {
    /// Endings that offer Try again under the answer.
    static func retried(_ ending: Ending?) -> Bool {
        ending == .timedOut || ending == .cutOff || ending == .gaveUp
    }

    /// An answer as shown: its words with a list's bullets, or (none) how it ended, never a guess.
    static func answerText(_ line: ChatLine) -> String {
        let text = line.text.trimmingCharacters(in: .whitespacesAndNewlines)
        return text.isEmpty ? AskWording.ended(line.ending) : AskWording.shown(text)
    }

    /// An answer with no words that ended badly is said in red.
    static func failedWords(_ line: ChatLine) -> Bool {
        line.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && line.ending != .answered && line.ending != .stopped && line.ending != nil
    }

    /// Which buttons a failure offers: Try again always; Download it again for a model on this device that won't start;
    /// "Ask uses…" only when the address or the model is at fault.
    static func offersRedownload(_ f: AskFailure, onDevice: Bool, downloadAvailable: Bool) -> Bool {
        f == .modelBroken && onDevice && downloadAvailable
    }

    static func offersAskUses(_ f: AskFailure, onDevice: Bool) -> Bool {
        f == .modelFailed || f == .badAddress || f == .notHomeNetwork || (f == .unreachable && !onDevice) || (f == .tooSlow && !onDevice)
    }

    /// The answers shown whole: the latest three; older ones fold to a few lines with More and Less.
    static func wholeAnswers(_ lines: [ChatLine]) -> Set<String> {
        Set(lines.filter { $0.speaker == .homefellow }.suffix(AskWording.wholeAnswers).map(\.id))
    }

    /// The three questions an empty chat offers, from the household.
    @MainActor
    static func suggestions(_ store: HomeStore) -> [String] {
        AskWording.suggestions(animals: store.lists.animals.map(\.name), hasVet: store.lists.providers.contains { $0.kind == "vet" })
    }

    /// Where Ask runs, as the foot of the chats says it.
    static func placeName(hub: Bool, model: AskModelChoice?) -> String {
        hub ? "through your home hub" : model?.isOnDevice == false ? "on a computer at home" : "on this \(PlatformDevice.word)"
    }
}

// MARK: The chats (AskDrawer.swift)

enum AskDrawerList {
    /// The chats in their groups, newest first, leaving out empty groups.
    static func groups(_ chats: [ChatSummary], today: Day, zone: TimeZone) -> [(name: String, chats: [ChatSummary])] {
        var out: [(name: String, chats: [ChatSummary])] = [("Today", []), ("Yesterday", []), ("Earlier this week", []), ("Earlier", [])]
        for c in chats {
            guard let date = moment(c.lastAt) else {
                out[3].chats.append(c)
                continue
            }
            let back = daysBack(Day(date, in: zone), today: today)
            let at = back <= 0 ? 0 : back == 1 ? 1 : back < 7 ? 2 : 3
            out[at].chats.append(c)
        }
        return out.filter { !$0.chats.isEmpty }
    }

    /// The chats whose title or questions hold the words searched, whatever their case and accents.
    static func matching(_ chats: [ChatSummary], _ search: String) -> [ChatSummary] {
        let words = search.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty else { return chats }
        let found: (String) -> Bool = { $0.range(of: words, options: [.caseInsensitive, .diacriticInsensitive]) != nil }
        return chats.filter { found($0.title) || ($0.questions ?? []).contains(where: found) }
    }

    /// When a chat was last asked: the time today and yesterday, the weekday this week, else the day.
    static func when(_ lastAt: String, today: Day, zone: TimeZone) -> String {
        guard let date = moment(lastAt) else { return "" }
        let day = Day(date, in: zone)
        let back = daysBack(day, today: today)
        if back <= 1 { return Wording.clock(WallTime(date, in: zone)) }
        return back < 7 ? Wording.weekday(day) : Wording.monthDay(day)
    }

    /// How many days before today a day is (0 today, 1 yesterday; negative in the future).
    static func daysBack(_ day: Day, today: Day) -> Int {
        Int((today.start(in: .gmt).timeIntervalSince(day.start(in: .gmt)) / 86_400).rounded())
    }

    static func moment(_ s: String) -> Date? {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        if let d = f.date(from: s) { return d }
        f.formatOptions = [.withInternetDateTime]
        return f.date(from: s)
    }

    /// The empty column's one line, in its middle under a chat symbol, with no search over nothing.
    static let noChats = "No chats yet."

    /// What the list says when a search finds none: "No chats about “biscuit”." (with no chats at all, the column
    /// says `noChats` in place of the search and the list).
    static func emptyLine(all: [ChatSummary]?, shown: Int, search: String) -> String? {
        if let all, all.isEmpty { return nil }
        if shown == 0, !search.trimmingCharacters(in: .whitespaces).isEmpty { return "No chats about \u{201C}\(search)\u{201D}." }
        return nil
    }
}
