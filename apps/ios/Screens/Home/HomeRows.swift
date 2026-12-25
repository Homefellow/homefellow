import Foundation

/// Search's words and matching. Checked in HomeLogicTests.swift.
enum HomeSearch {
    /// Nothing found, in the design's voice: "Nothing matches “Dr Lee”."
    static func nothing(_ query: String) -> String {
        "Nothing matches “\(query.trimmingCharacters(in: .whitespaces))”."
    }

    /// Open to-dos whose title has the words, at most 20.
    static func matching(_ todos: [DueTodo], _ q: String) -> [DueTodo] {
        Array(todos.filter { $0.open && !$0.done && $0.title.localizedStandardContains(q) }.prefix(20))
    }

    /// Events whose title has the words (busy ones have none), one per event, at most 20.
    static func matching(_ items: [AgendaItem], _ q: String) -> [AgendaItem] {
        var seen = Set<RowID>()
        return Array(items.filter { ($0.title ?? "").localizedStandardContains(q) && !$0.gone && seen.insert($0.event).inserted }.prefix(20))
    }

    /// "Thursday, November 26, 9 am".
    static func when(_ e: AgendaItem, today: Day) -> String {
        guard let s = e.startTime else { return "" }
        let day = Wording.dayHeading(s.day, today: today)
        if case .at(let w) = s, !e.allDay { return "\(day), \(Wording.clock(w, inRange: true))" }
        return day
    }

    static func prompt(_ household: String?) -> String {
        "Search \(HomeWords.possessive(HomeWords.inSentence(household ?? "Home"))) home"
    }
}

/// A row's words.
enum PageRows {
    static func title(_ item: HomeComingItem) -> String {
        switch item {
        case .event(let o): o.title ?? "Busy"
        case .todo(let t): t.title
        case .birthday(let b): b.title
        }
    }

    /// "Saturday, 9:30 am · Paws & Claws", "By December 1 · Jo", "Turns 10".
    static func sub(_ item: HomeComingItem, today: Day, name: (RowID?) -> String?) -> String? {
        let parts = subParts(item, today: today, name: name)
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }

    /// The second line's facts, each kept whole: ["Saturday, 9:30 am", "Paws & Claws"]; "Was due Monday" and who's
    /// doing it ("Jo") as a second fact rather than part of the sentence.
    static func subParts(_ item: HomeComingItem, today: Day, name: (RowID?) -> String?) -> [String] {
        switch item {
        case .event(let o):
            return [when(o, today: today), o.place].compactMap { $0 }
        case .todo(let t):
            return [Wording.todoLine(t, today: today), name(t.who)].compactMap { $0 }
        case .birthday(let b):
            return b.turns.map { [$0] } ?? []
        }
    }

    /// An event's when beside its leaf, which already says the date: "Today, 9 am", "Saturday, 4:30 pm".
    static func when(_ o: Occurrence, today: Day) -> String {
        let day = o.day == today ? "Today" : o.day == today.adding(days: 1) ? "Tomorrow" : Wording.weekday(o.day)
        guard !o.allDay, case .at(let w) = o.starts else { return day }
        return "\(day), \(Wording.clock(w, inRange: true))"
    }

    /// "Jan" … "Dec".
    static func shortMonth(_ m: Int) -> String {
        let names = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
        return (1...12).contains(m) ? names[m - 1] : ""
    }

    static func isBirthday(_ item: HomeComingItem) -> Bool {
        switch item {
        case .birthday: true
        case .event(let o): o.madeBy == PageComing.birthdayRule
        case .todo: false
        }
    }
}

/// A contact detail's tap (docs/app.md section 15: a phone number calls, an email writes, a website opens in
/// Safari, an address opens Maps). Checked in HomeLogicTests.swift.
enum HomeContact {
    /// The link a tap opens, or nil for a detail that has none.
    static func url(_ id: String, _ raw: String) -> URL? {
        let t = raw.trimmingCharacters(in: .whitespaces)
        guard !t.isEmpty else { return nil }
        switch id {
        case "phone", "claims_phone", "roadside_phone", "after_hours_phone", "outage_phone":
            let digits = t.filter { $0.isNumber || $0 == "+" }
            return digits.isEmpty ? nil : URL(string: "tel:" + digits)
        case "email": return URL(string: "mailto:" + t)
        case "website": return URL(string: t.contains("://") ? t : "https://" + t)
        case "address": return URL(string: "maps://?q=" + (t.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed) ?? ""))
        default: return nil
        }
    }

    /// The glyph that says what a tap does.
    static func symbol(_ id: String) -> String? {
        switch id {
        case "phone", "claims_phone", "roadside_phone", "after_hours_phone", "outage_phone": "phone.fill"
        case "email": "envelope"
        case "website": "safari"
        case "address": "map"
        default: nil
        }
    }

    /// After a tap: the phone opened the link, or it couldn't (a simulator has no phone), and the small menu of
    /// Copy and Change shows instead, so a tap always does something a person can see.
    static func needsMenu(opened: Bool) -> Bool { !opened }
}
