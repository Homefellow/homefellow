import Foundation

// The few ways of saying a date or a time that several screens share, in docs/app.md's words: "9:00 am",
// "All day", "5 to 6 pm"; "Today", "Tomorrow", "Thursday, November 26"; "Due today", "By March 31", "the week of
// November 23".

enum Wording {
    /// A no-break space: times and short dates never break across lines.
    static let nbsp = "\u{00A0}"

    /// An agenda item's time for its 72 pt column, kept whole ("9 to 10 am" never breaks): show it with
    /// `TimeText`.
    static func time(_ item: AgendaItem) -> String { timeParts(item).replacingOccurrences(of: " ", with: nbsp) }

    private static func timeParts(_ item: AgendaItem) -> String {
        guard !item.allDay, case .at(let s)? = item.startTime else { return "All day" }
        guard case .at(let e)? = item.endTime, e.day == s.day, e != s else { return clock(s) }
        // "5 to 6 pm" when both are in the same half of the day; "11 am to 12:30 pm" otherwise.
        let sameHalf = (s.hour < 12) == (e.hour < 12)
        return "\(clock(s, inRange: true, half: !sameHalf)) to \(clock(e, inRange: true))"
    }

    /// "9:00 am"; in a range "9 am" or "9:30 am"; with `half: false`, no am or pm ("5" in "5 to 6 pm").
    static func clock(_ w: WallTime, inRange: Bool = false, half: Bool = true) -> String {
        let h = w.hour % 12 == 0 ? 12 : w.hour % 12
        let m = w.minute == 0 ? (inRange ? "" : ":00") : String(format: ":%02d", w.minute)
        return "\(h)\(m)" + (half ? (w.hour < 12 ? " am" : " pm") : "")
    }

    /// A day's heading: "Today", "Tomorrow", then "Thursday, November 26".
    static func dayHeading(_ day: Day, today: Day) -> String {
        if day == today { return "Today" }
        if day == today.adding(days: 1) { return "Tomorrow" }
        return longDay(day)
    }

    /// "Thursday, November 26".
    static func longDay(_ day: Day) -> String { format(day, "EEEEMMMMd") }
    /// "Tuesday".
    static func weekday(_ day: Day) -> String { format(day, "EEEE") }
    /// "November 24".
    static func monthDay(_ day: Day) -> String { format(day, "MMMMd") }
    /// "Thursday", for "Add to Thursday".
    static func shortName(_ day: Day, today: Day) -> String {
        day == today ? "today" : day == today.adding(days: 1) ? "tomorrow" : weekday(day)
    }

    /// A to-do's second line: "Due today", "By March 31", "The week of November 23", "Was due Sunday".
    static func todoLine(_ t: DueTodo, today: Day) -> String? {
        guard let due = t.due else { return nil }
        if t.overdue || due < today { return wasDue(due, today: today) }
        if t.target, let week = t.weekOf { return "The week of \(monthDay(week))" }
        if due == today { return "Due today" }
        if due == today.adding(days: 1) { return "Due tomorrow" }
        return "By \(monthDay(due))"
    }

    /// A to-do whose day has passed, said calmly in the row's usual grey (docs/app.md, Today, What needs you):
    /// "Was due yesterday", "Was due Sunday" within the week, "Was due November 29" further back. Never the word
    /// "overdue", never red, no count. Every platform's to-do line says it in these words: iPhone, iPad and the Mac
    /// call this (through `TodoWords.line` and `todoLine` too).
    static func wasDue(_ due: Day, today: Day) -> String {
        if due >= today.adding(days: -1) { return "Was due yesterday" }
        if due > today.adding(days: -7) { return "Was due \(weekday(due))" }
        return "Was due \(monthDay(due))"
    }

    /// A sentence whose last two words never part across lines (a no-break space between them), so a paragraph
    /// never ends with one word alone on its last line.
    static func keepLastWords(_ text: String) -> String {
        guard let space = text.lastIndex(of: " ") else { return text }
        return text.replacingCharacters(in: space...space, with: nbsp)
    }

    /// A day in a template's words. A day is a date with no time, so it is worded at its start in GMT.
    private static func format(_ day: Day, _ template: String) -> String {
        Formatters.shared.formatter(template, zone: .gmt).string(from: day.start(in: .gmt))
    }
}

/// Date formatters made once for each template, locale, calendar, hour cycle and time zone, and reused: making
/// one costs far more than using it, and words are made in view bodies. The key carries everything a formatter
/// takes from the phone, so a change of language, region, calendar or 12/24-hour setting (or of the household's
/// zone, for a caller that passes it) makes a new one rather than reusing a stale one. Safe from any thread: the
/// table is behind a lock, and Foundation's date formatters may be used from several threads once set up.
final class Formatters: @unchecked Sendable {
    static let shared = Formatters()

    private let lock = NSLock()
    private var made: [String: DateFormatter] = [:]

    /// The formatter for `template` (`setLocalizedDateFormatFromTemplate`) in `zone`, in the phone's current
    /// locale and calendar.
    func formatter(_ template: String, zone: TimeZone) -> DateFormatter {
        let locale = Locale.current
        let calendar = Calendar.current
        let key = "\(template)|\(locale.identifier)|\(locale.hourCycle)|\(calendar.identifier)|\(calendar.firstWeekday)|\(zone.identifier)"
        lock.lock()
        defer { lock.unlock() }
        if let f = made[key] { return f }
        let f = DateFormatter()
        f.locale = locale
        f.calendar = calendar
        f.timeZone = zone
        f.setLocalizedDateFormatFromTemplate(template)
        made[key] = f
        return f
    }
}
