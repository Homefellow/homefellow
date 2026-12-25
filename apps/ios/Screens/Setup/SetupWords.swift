import Foundation

// The ways setup and Settings say things in docs/app.md's words: "Birthday March 3.", "The Riveras' week",
// "Invite Jo", "Here 3 days ago", "Read at 7:02 am". Pure, so they're checked by SetupChecks.

enum SetupWords {
    /// "March 3".
    static func monthDay(month: Int, day: Int) -> String {
        guard let d = Day(year: 2000, month: month, day: day) else { return "" }
        return Wording.monthDay(d)
    }

    /// "The Riveras' week", "The Lees' home", "Sam's week".
    static func possessive(_ name: String) -> String {
        let name = name.trimmed
        return name.lowercased().hasSuffix("s") ? name + "'" : name + "'s"
    }

    /// "Bringing in the Riveras' home…": the household's name with its "The" in lower case mid-sentence.
    static func midSentence(_ household: String) -> String {
        let name = household.trimmed
        if name.hasPrefix("The ") { return "the " + name.dropFirst(4) }
        return name
    }

    /// "Bringing in the Riveras' home…", or "Bringing in your home…" before its name is known.
    static func bringingIn(_ household: String?) -> String {
        guard let h = household, !h.trimmed.isEmpty else { return "Bringing in your home…" }
        return "Bringing in \(possessive(midSentence(h))) home…"
    }

    /// The invite's heading and line (section 5): "Invite Jo" and "Send Jo a link. It works once, for a day." when
    /// there's exactly one other grown-up; otherwise "Invite someone" and "Send a link. It works once, for a day."
    /// What a grown-up's phone can do, said on its invite: a partner is a full co-owner.
    static let grownUpCan = "They'll be able to do everything you can, including removing phones and making a new recovery code."

    static func invite(otherGrownUps: [String], child: Bool) -> (heading: String, line: String) {
        if child {
            return ("Invite a child's device",
                    "They'll see the family's week, to-dos and home, and can add and tick things. They can't invite or remove phones. The link works once, for a day.")
        }
        if otherGrownUps.count == 1, let jo = otherGrownUps.first {
            return ("Invite \(jo)", "Send \(jo) a link. It works once, for a day.")
        }
        return ("Invite someone", "Send a link. It works once, for a day.")
    }

    /// Under the code to scan. The design's "Jo scans this with her iPhone's camera." names no pronoun here:
    /// nothing is inferred from a name (AGENTS.md), and setup doesn't ask.
    /// On an iPad the other device isn't "the other iPhone": it's their phone.
    static func scanLine(otherGrownUps: [String], child: Bool, device: String = PlatformDevice.word) -> String {
        let theirs = device == "iPhone" ? "iPhone" : "phone"
        if !child, otherGrownUps.count == 1, let jo = otherGrownUps.first {
            return "\(jo) scans this with their \(theirs)'s camera."
        }
        return child ? "Scan this with the camera on the child's iPhone or iPad." : "Scan this with the other \(theirs)'s camera."
    }

    /// The message with the link: "Join the Riveras on Homefellow".
    static func shareMessage(_ household: String?) -> String {
        guard let h = household, !h.trimmed.isEmpty else { return "Join us on Homefellow" }
        return "Join \(midSentence(h)) on Homefellow"
    }

    /// When a phone was last seen (Settings, Phones and iPads): "Here today", "Here yesterday", "Here 3 days ago".
    static func lastSeen(_ at: Moment?, today: Day, zone: TimeZone) -> String? {
        guard let at else { return nil }
        let day = Day(at.date, in: zone)
        let days = Day.utc.dateComponents([.day], from: day.start(in: .gmt), to: today.start(in: .gmt)).day ?? 0
        switch days {
        case ...0: return "Here today"
        case 1: return "Here yesterday"
        default: return "Here \(days) days ago"
        }
    }

    /// When a calendar was last read: "Read at 7:02 am" today, "Read November 20" before.
    static func readAt(_ at: Moment?, today: Day, zone: TimeZone) -> String? {
        guard let at else { return nil }
        let wall = WallTime(at.date, in: zone)
        if wall.day == today { return "Read at \(Wording.clock(wall))" }
        return "Read \(Wording.monthDay(wall.day))"
    }

    /// How a calendar shows, as its row says it: "Everything", "Busy only", "Off".
    static func shown(_ s: ShownAs?) -> String {
        switch s {
        case .busyOnly: "Busy only"
        case .off: "Off"
        default: "Everything"
        }
    }

    /// The 24 words as text for Save or print: numbered, one to a line.
    static func wordsAsText(_ words: [String]) -> String {
        words.enumerated().map { "\($0.offset + 1). \($0.element)" }.joined(separator: "\n")
    }

    /// The 24 words read from what was pasted: split on spaces, new lines, commas and numbers, lower-cased.
    static func pastedWords(_ text: String) -> [String] {
        let pieces = text.prefix(InviteLink.longest).lowercased().split { !$0.isLetter }
        return pieces.map(String.init)
    }
}
