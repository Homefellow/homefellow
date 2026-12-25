import Foundation

/// One chip in a turn's trail.
struct TrailChip: Identifiable, Equatable {
    enum State: Equatable { case running, found, nothing }
    /// Its picture: someone's or something's face, or a symbol for what was looked at.
    enum Glyph: Equatable {
        case face(RowID, String)
        case days, todos, lastDone, search, history, page

        var symbol: String {
            switch self {
            case .face: "person.crop.circle"
            case .days: "calendar"
            case .todos: "checklist"
            case .lastDone: "clock.arrow.circlepath"
            case .search: "magnifyingglass"
            case .history: "clock"
            case .page: "doc.text"
            }
        }
    }

    let id: String
    let words: String
    let state: State
    let glyph: Glyph
    let lookup: LookedUp

    /// It opens what it names: once found, and only a page, days or the to-dos.
    var opens: Bool { state == .found && (lookup.entity != nil || lookup.from != nil || lookup.lookup == "todos") }
}

enum AskTrail {
    /// Past this many chips, the trail shows `shownWhenFolded` and "+N".
    static let foldAfter = 5
    static let shownWhenFolded = 4
    /// Where "Show lookups that found nothing" is kept (Settings → About → For testing); on unless turned off.
    static let showNothingKey = "testing.askShowNothing"
    static let showNothingByDefault = true

    /// Its label: "Looking" while it works, "Looked at" once answered.
    static func label(working: Bool) -> String { working ? "Looking" : "Looked at" }

    /// The chips: what ended (found, then found-nothing kept in place), then what's under way.
    static func chips(done: [LookedUp], running: [LookedUp] = [], showNothing: Bool, today: Day) -> [TrailChip] {
        var out: [TrailChip] = []
        var keys = Set<String>()
        for (n, l) in done.enumerated() {
            let state: TrailChip.State = l.found ? .found : .nothing
            if state == .nothing && !showNothing { continue }
            let words = state == .found ? foundWords(l, today: today) : nothingWords(l, today: today)
            // A page and its work history open the same record but show different evidence.
            let key: String
            if state == .nothing {
                key = "none:\(words)"
            } else if let from = l.from {
                key = "days:\(from.description)-\(l.to?.description ?? "")-\(l.entity ?? "")"
            } else if let entity = l.entity {
                key = l.lookup == "last_done" ? "last_done:\(entity):\(words)" : "entity:\(entity)"
            } else {
                key = "words:\(words)"
            }
            guard keys.insert(key).inserted else { continue }
            out.append(TrailChip(id: "done:\(n)", words: words, state: state, glyph: glyph(l), lookup: l))
        }
        for (n, l) in running.enumerated() {
            out.append(TrailChip(id: "running:\(n)", words: runningWords(l, today: today), state: .running, glyph: glyph(l), lookup: l))
        }
        return out
    }

    /// The chips shown, and how many more stay folded under "+N".
    static func folded(_ chips: [TrailChip], unfolded: Bool) -> (shown: [TrailChip], more: Int) {
        guard !unfolded, chips.count > foldAfter else { return (chips, 0) }
        return (Array(chips.prefix(shownWhenFolded)), chips.count - shownWhenFolded)
    }

    static func glyph(_ l: LookedUp) -> TrailChip.Glyph {
        switch l.lookup {
        case "whats_on", "events_between": return l.entity.map { .face($0, l.name ?? "") } ?? .days
        case "todos": return l.entity.map { .face($0, l.name ?? "") } ?? .todos
        case "last_done": return .lastDone
        case "search": return .search
        case "history": return .history
        default: return l.entity.map { .face($0, l.name ?? "") } ?? .page
        }
    }

    /// The days a lookup asked for in its own words ("This weekend", "Saturday"), or the days it read.
    private static func days(_ l: LookedUp, today: Day) -> String {
        if let asked = l.asked?.trimmingCharacters(in: .whitespaces), !asked.isEmpty, !asked.contains(where: \.isNumber) {
            return asked.capitalizedFirst
        }
        return AskWording.span(l.from, l.to, today: today) ?? l.asked ?? "The calendar"
    }

    /// A finished lookup's words: "Biscuit", "This weekend", "To-dos about Biscuit", "Take Biscuit to the groomer".
    static func foundWords(_ l: LookedUp, today: Day) -> String {
        switch l.lookup {
        case "entity_page", "find_entity": return l.name ?? l.asked ?? "A page"
        case "whats_on", "events_between":
            let d = days(l, today: today)
            return l.name.map { "\($0), \(d.lowercasedFirstUnlessName)" } ?? d
        case "search": return l.asked.map { "\u{201C}\($0)\u{201D}" } ?? "Search"
        default: return AskWording.chip(l, today: today)
        }
    }

    /// A lookup that found nothing, said plainly: "Nothing on Sunday", "Nothing about “flu jab”", "No to-dos about Ivy".
    static func nothingWords(_ l: LookedUp, today: Day) -> String {
        switch l.lookup {
        case "whats_on", "events_between":
            if let name = l.name { return "Nothing for \(name)" }
            let d = days(l, today: today)
            let lower = d.lowercasedFirstUnlessName
            let plain = ["today", "tomorrow", "this", "next"].contains { lower.hasPrefix($0) }
            return plain ? "Nothing \(lower)" : "Nothing on \(d)"
        case "search": return l.asked.map { "Nothing about \u{201C}\($0)\u{201D}" } ?? "Nothing found"
        case "todos": return l.name.map { "No to-dos about \($0)" } ?? "No to-dos"
        case "entity_page", "find_entity": return l.asked.map { "No page for \u{201C}\($0)\u{201D}" } ?? "No page"
        case "last_done": return l.asked.map { "Nothing on \u{201C}\($0)\u{201D}" } ?? "Nothing on when it was done"
        case "address_book": return "Nothing in the address book"
        default: return "Nothing found"
        }
    }

    /// A lookup under way, by what it was asked: "Biscuit", "This weekend", "“flu jab”".
    static func runningWords(_ l: LookedUp, today: Day) -> String {
        switch l.lookup {
        case "entity_page", "find_entity": return l.name ?? l.asked ?? "A page"
        case "whats_on", "events_between":
            let d = days(l, today: today)
            return l.name.map { "\($0), \(d.lowercasedFirstUnlessName)" } ?? d
        case "search": return l.asked.map { "\u{201C}\($0)\u{201D}" } ?? "Search"
        case "todos": return l.name.map { "To-dos about \($0)" } ?? "To-dos"
        default: return l.asked ?? "Looking"
        }
    }

    /// For "Show Ask's working": the lookup's name and arguments, then (once it ended) its time and rows.
    static func debugLines(_ l: LookedUp) -> [String] {
        var lines = ["\(l.lookup) \(l.args ?? "")".trimmingCharacters(in: .whitespaces)]
        if let ms = l.ms {
            let rows = l.rows.map { $0 == 1 ? "1 row" : "\($0) rows" } ?? ""
            lines.append([("\(ms) ms"), rows].filter { !$0.isEmpty }.joined(separator: ", "))
        }
        return lines
    }

    /// "Copy the workings": the question, each lookup with what it was asked, found and took, the answer, and where
    /// its time went; for a bug report. It holds the home's words, so it leaves the device only by the person's paste.
    static func workings(question: String?, line: ChatLine, model: String?) -> String {
        var out: [String] = []
        if let question { out.append("Question: \(question)") }
        if let model { out.append("Model: \(model)") }
        for l in line.lookedUp {
            var parts = ["\(l.lookup) \(l.args ?? "")".trimmingCharacters(in: .whitespaces)]
            parts.append(l.found ? "found" : "found nothing")
            if let m = l.matched { parts.append("matched: \(m)") }
            if let ms = l.ms { parts.append("\(ms) ms") }
            if let rows = l.rows { parts.append("\(rows) rows") }
            out.append("Lookup: " + parts.joined(separator: "; "))
        }
        out.append("Answer: \(line.text)")
        if let e = line.ending { out.append("Ended: \(e.rawValue)") }
        if let t = line.timings, !t.isEmpty { out.append("Timings: \(t)") }
        return out.joined(separator: "\n")
    }
}

extension String {
    /// The first letter in lower case unless the word is a weekday's or a month's name: "this weekend", "Saturday".
    var lowercasedFirstUnlessName: String {
        let names = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday", "January", "February", "March",
                     "April", "May", "June", "July", "August", "September", "October", "November", "December"]
        return names.contains { hasPrefix($0) } ? self : lowercasedFirst
    }

    /// The first letter in upper case: "this weekend" → "This weekend".
    var capitalizedFirst: String { prefix(1).uppercased() + dropFirst() }
}
