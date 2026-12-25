import Foundation
import SwiftUI

/// "Stop 'Take Biscuit to the groomer'? It won't come back."
enum StopWords {
    static func question(_ title: String) -> String { "Stop \u{2018}\(title)\u{2019}? It won't come back." }
}

/// "Remove 'Biscuit's grooming'? It won't come back.", for a repeating to-do (TodoSheetScreen.swift).
enum RemoveWords {
    static func todo(_ title: String) -> String { "Remove \u{2018}\(title)\u{2019}? It won't come back." }
    /// "Remove 'Dentist'?", for an event kept in Homefellow (NewEventSheet.swift).
    static func event(_ title: String) -> String { "Remove \u{2018}\(title)\u{2019}?" }
}

/// The foot's first words: "From the Family calendar.", "From your Calendar." (a calendar called Calendar), or
/// "From its calendar." when it has no name.
enum EventFoot {
    static func from(_ name: String?) -> String {
        guard let name, !name.trimmingCharacters(in: .whitespaces).isEmpty else { return "From its calendar." }
        if name.lowercased().hasSuffix("calendar") { return "From your \(name)." }
        return "From the \(name) calendar."
    }

    /// The whole foot: "From the Family calendar. Sam's iPhone keeps it up to date." with, when this device can't
    /// change it, "To change it, use Apple Calendar on Sam's iPhone."; "Kept in Homefellow" for its own; and
    /// "Added by Jo." for one someone added in Homefellow. The current device names itself through PlatformDevice.
    static func line(calendarName: String?, onCalendar: Bool, sender: String?, editableHere: Bool, addedBy: String?) -> String {
        let added = addedBy.map { " Added by \($0)." } ?? ""
        guard onCalendar else { return added.isEmpty ? "Kept in Homefellow" : "Kept in Homefellow." + added }
        var words = from(calendarName)
        if let sender { words += " \(sender) keeps it up to date." }
        if !editableHere, let sender, sender != "This \(PlatformDevice.word)" { words += " To change it, use Apple Calendar on \(sender)." }
        return words + added
    }
}

/// Directions to an event's place: Apple Maps, asked for the way there from where the phone is.
enum EventDirections {
    static func url(_ place: String) -> URL? {
        let p = place.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !p.isEmpty else { return nil }
        var parts = URLComponents(string: "https://maps.apple.com/")
        parts?.queryItems = [URLQueryItem(name: "daddr", value: p)]
        return parts?.url
    }
}

/// The kinds an event can be, as the core keeps them.
enum EventKinds {
    /// Off for version 1: nothing acts on an event's kind yet, so it's one more row to wonder about. Turn on to bring
    /// the Kind menu back on an event's sheet.
    static let shown = false
    static let all = ["appointment", "practice", "game", "class", "birthday", "birthday_party", "trip", "other"]
}

/// Detect links in calendar notes and identify truncated text.
enum CalendarNotesText {
    static let rest = "The rest is in Apple Calendar."

    static func linked(_ text: String, cut: Bool) -> AttributedString {
        let whole = cut ? text + "\u{2026}" : text
        var out = AttributedString(whole)
        let types: NSTextCheckingResult.CheckingType = [.link, .phoneNumber]
        guard let detector = try? NSDataDetector(types: types.rawValue) else { return out }
        let ns = whole as NSString
        for m in detector.matches(in: whole, range: NSRange(location: 0, length: ns.length)) {
            guard let r = Range(m.range, in: whole), let ar = Range(r, in: out) else { continue }
            if let url = m.url { out[ar].link = url }
            else if let phone = m.phoneNumber, let url = URL(string: "tel:" + phone.filter { $0.isNumber || $0 == "+" }) { out[ar].link = url }
            out[ar].underlineStyle = .single
        }
        return out
    }
}

extension EventWords {
    /// An event row's words, from the store's faces: for rows not built with the agenda's (a day's page, Month).
    @MainActor
    init(_ item: AgendaItem, day: Day, store: HomeStore) {
        self.init(item, day: day) { id in store.entity(id).map { Face(id: $0.id, name: $0.name, picture: $0.picture) } }
    }
}

extension TodayWords {
    /// A week's heading: its month ("December 2026") when all seven days are in it, else both ends in full month names
    /// ("November 29 \u{2013} December 5"; across a new year, "December 27, 2026 \u{2013} January 2, 2027")
    /// (TodayWeekMonth.swift; the strip's StripWeek.title leans on it).
    static func weekTitle(first: Day, last: Day) -> String {
        if first.year == last.year, first.month == last.month { return monthTitle(year: first.year, month: first.month) }
        let template = first.year == last.year ? "MMMMd" : "MMMMdyyyy"
        let f = Formatters.shared.formatter(template, zone: .gmt)
        return "\(f.string(from: first.start(in: .gmt))) \u{2013} \(f.string(from: last.start(in: .gmt)))"
    }
}
