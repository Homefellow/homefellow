import Foundation

// The words and the day arithmetic behind Today, a day, an event and to-dos (docs/app.md sections 8 to 13). Plain
// Foundation, no SwiftUI, so TodayLogicTests.swift can run it on the Mac without the app. Every time shown comes from
// the core's own wall times in the household's zone (`AgendaItem.starts`/`ends`); nothing here turns a moment into a
// day, so a change of clocks or a phone in another zone never moves an event to the wrong day.

// MARK: Times

enum TodayWords {
    /// "9:00 am"; in a range "9" or "9:30" with `half` deciding whether am or pm follows.
    static func clock(_ w: WallTime, inRange: Bool = false, half: Bool = true) -> String {
        let h = w.hour % 12 == 0 ? 12 : w.hour % 12
        let m = w.minute == 0 ? (inRange ? "" : ":00") : String(format: ":%02d", w.minute)
        return "\(h)\(m)" + (half ? (w.hour < 12 ? " am" : " pm") : "")
    }

    /// "9 to 10 am", "11 am to 12:30 pm", "10 pm to 1 am" (crossing midnight), or "9:00 am" when it has no length.
    static func range(_ s: WallTime, _ e: WallTime) -> String {
        guard e > s else { return clock(s) }
        let sameHalf = (s.hour < 12) == (e.hour < 12) && e.day == s.day
        return "\(clock(s, inRange: true, half: !sameHalf)) to \(clock(e, inRange: true))"
    }

    /// How an item's time reads in the agenda's 72 pt column: "All day", "5 to 6 pm", "10 pm to 1 am", or for
    /// something longer than a day "From 6 pm" (its last day is said in `until`).
    static func time(_ item: AgendaItem) -> String {
        guard !item.allDay, case .at(let s)? = item.startTime else { return "All day" }
        guard case .at(let e)? = item.endTime else { return clock(s) }
        return crossesMoreThanMidnight(s, e) ? "From \(clock(s, inRange: true))" : range(s, e)
    }

    /// The agenda's column: always the same form as `time` (start and end whenever it has an end, crossing midnight
    /// too; "From 6 pm" for a day or more; the start alone only for something with no length), never cut or shrunk.
    /// It may break only between the two times: "4:30 to" / "5:30 pm".
    static func column(_ item: AgendaItem) -> String { unbroken(time(item)) }

    /// A time's words with no break inside a clock ("5:30 pm", "All day"): only " to " can break.
    static func unbroken(_ words: String) -> String {
        words.components(separatedBy: " to ").map { $0.replacingOccurrences(of: " ", with: "\u{00A0}") }.joined(separator: " to ")
    }

    /// An event row's second line, "Sam and Theo · Clip Joint Barbers": it may break at the dot, and never inside a
    /// name or a place that would fit whole on a line of its own (about 30 letters).
    static func secondLine(_ names: [String], place: String?) -> String {
        func whole(_ s: String) -> String { s.count <= 30 ? s.replacingOccurrences(of: " ", with: "\u{00A0}") : s }
        let who = names.isEmpty ? nil : ListFormatter.localizedString(byJoining: names.map(whole))
        return [who, place.map(whole)].compactMap { $0 }.joined(separator: " · ")
    }

    /// For an item on a day after its first ("Until 1 am", "Until Friday, November 27"), or nil.
    static func until(_ item: AgendaItem, on day: Day) -> String? {
        switch (item.startTime, item.endTime) {
        case (.day(let s)?, .day(let e)?):
            // An all-day item's end is the day after its last.
            let last = e.adding(days: -1)
            return last > s ? "Until \(TodayWords.longDay(last))" : nil
        case (.at(let s)?, .at(let e)?):
            if day <= s.day { return crossesMoreThanMidnight(s, e) ? "Until \(TodayWords.longDay(e.day)), \(clock(e, inRange: true))" : nil }
            if e.day == day { return "Until \(clock(e, inRange: true))" }
            return "Until \(TodayWords.longDay(e.day)), \(clock(e, inRange: true))"
        default:
            return nil
        }
    }

    /// True for a timed item of a day or more ("Friday 6 pm to Saturday 8 pm"): shown once, as "From 6 pm", with its
    /// end. One that only crosses midnight ("10 pm to 1 am") reads as a range.
    static func crossesMoreThanMidnight(_ s: WallTime, _ e: WallTime) -> Bool {
        if e.day <= s.day { return false }
        if e.day == s.day.adding(days: 1) { return e.hour * 60 + e.minute >= s.hour * 60 + s.minute }
        return true
    }

    /// An event's sheet: "Thursday, November 26, 9 to 10 am", "Thursday, November 26, all day", "Friday,
    /// November 27 to Sunday, November 29".
    static func when(_ item: AgendaItem) -> String {
        switch (item.startTime, item.endTime) {
        case (.day(let s)?, .day(let e)?):
            let last = e.adding(days: -1)
            return last > s ? "\(TodayWords.longDay(s)) to \(TodayWords.longDay(last))" : "\(TodayWords.longDay(s)), all day"
        case (.at(let s)?, .at(let e)?):
            if crossesMoreThanMidnight(s, e) { return "\(TodayWords.longDay(s.day)), \(clock(s, inRange: true)) to \(TodayWords.longDay(e.day)), \(clock(e, inRange: true))" }
            return "\(TodayWords.longDay(s.day)), \(range(s, e))"
        case (.at(let s)?, _): return "\(TodayWords.longDay(s.day)), \(clock(s))"
        case (.day(let s)?, _): return "\(TodayWords.longDay(s)), all day"
        default: return ""
        }
    }

    /// "Jo is busy", for an event on a calendar shown as busy only.
    static func busy(_ item: AgendaItem) -> String {
        "\(item.calendar?.busyOwner?.name ?? item.calendar?.whose?.name ?? "Someone") is busy"
    }

    /// An item's title as a row shows it: its own, or "Jo is busy".
    static func title(_ item: AgendaItem) -> String {
        item.isBusyOnly ? busy(item) : (item.title ?? "")
    }

    /// "Add to Thursday": today, tomorrow, the weekday within the coming week, else the date ("December 14").
    static func dayName(_ day: Day, today: Day) -> String {
        if day == today { return "today" }
        if day == today.adding(days: 1) { return "tomorrow" }
        if day > today && day < today.adding(days: 7) { return TodayWords.weekday(day) }
        return TodayWords.monthDay(day)
    }

    /// Week's short time for an item on one of its days: "All day", the start on its first day ("9 am", "6 pm"),
    /// and on a later day it runs into, "Until 12:30 am".
    static func weekLine(_ item: AgendaItem, on day: Day) -> String {
        if item.allDay { return "All day" }
        guard case .at(let s)? = item.startTime else { return "" }
        if s.day < day, case .at(let e)? = item.endTime {
            return e.day == day ? "Until \(clock(e, inRange: true))" : "All day"
        }
        return clock(s, inRange: true)
    }

    /// "Add to Sunday" on a day's own page, where the day is in view: today, tomorrow, else its weekday.
    static func ownDayName(_ day: Day, today: Day) -> String {
        if day == today { return "today" }
        if day == today.adding(days: 1) { return "tomorrow" }
        return TodayWords.weekday(day)
    }

    /// The week strip's letter and date, "T 24".
    static func stripLetter(_ day: Day) -> String { formatter("EEEEE").string(from: day.start(in: .gmt)) }

    /// "Tue 24", Week's day on the left; "Sat 28", New event's day taps.
    static func shortDay(_ day: Day) -> String { "\(formatter("EEE").string(from: day.start(in: .gmt))) \(day.day)" }

    /// "November 2026", Month's heading.
    static func monthTitle(year: Int, month: Int) -> String {
        guard let first = Day(year: year, month: month, day: 1) else { return "" }
        return formatter("MMMMyyyy").string(from: first.start(in: .gmt))
    }

    /// Keep both the month and weekday in the compact day toolbar.
    static func compactDay(_ day: Day) -> String { formatter("EEEMMMd").string(from: day.start(in: .gmt)) }

    /// "Thursday, November 26", as `Wording.longDay`, from a formatter made once.
    static func longDay(_ day: Day) -> String { formatter("EEEEMMMMd").string(from: day.start(in: .gmt)) }

    /// "Tuesday", as `Wording.weekday`, from a formatter made once.
    static func weekday(_ day: Day) -> String { formatter("EEEE").string(from: day.start(in: .gmt)) }

    /// A day's heading, as `Wording.dayHeading`, from a formatter made once.
    static func dayHeading(_ day: Day, today: Day) -> String {
        day == today ? "Today" : day == today.adding(days: 1) ? "Tomorrow" : longDay(day)
    }

    /// One formatter for each template, made once (making one costs more than a row's whole layout); formatting with
    /// one is safe from any thread.
    private static let formatters: [String: DateFormatter] = Dictionary(uniqueKeysWithValues: ["EEEEE", "EEE", "MMMMyyyy", "EEEMMMd", "EEEEMMMMd", "EEEE", "MMMMd"].map { t in
        let f = DateFormatter()
        f.setLocalizedDateFormatFromTemplate(t)
        f.timeZone = .gmt
        return (t, f)
    })
    private static func formatter(_ template: String) -> DateFormatter { formatters[template]! }

    /// "October 3".
    static func monthDay(_ day: Day) -> String { formatter("MMMMd").string(from: day.start(in: .gmt)) }

    /// "Booked: Wednesday, December 2, 10 am".
    static func booked(_ item: AgendaItem) -> String {
        switch item.startTime {
        case .at(let s)?: "Booked: \(TodayWords.longDay(s.day)), \(clock(s, inRange: true))"
        case .day(let d)?: "Booked: \(TodayWords.longDay(d))"
        case nil: "Booked"
        }
    }
}

// MARK: How an event repeats

enum RepeatWords {
    private static let order = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]

    /// "Every Tuesday", "Every 2 weeks on Monday and Thursday", "Every month on the 9th", "The second Tuesday of
    /// every month", "Every year", with " until March 9" or ", 12 times"; "Repeats" for a pattern too
    /// complicated to say. Weekdays in the household's week order.
    static func words(_ r: RepeatRule, weekStarts: String?) -> String {
        guard !r.complicated, let frequency = r.frequency else { return "Repeats" }
        let n = max(1, r.interval)
        let days = sorted(r.weekdays, weekStarts: weekStarts).map { $0.capitalized }
        let dayList = ListFormatter.localizedString(byJoining: days)
        var words: String
        switch frequency {
        case "daily":
            words = n == 1 ? "Every day" : "Every \(n) days"
        case "weekly":
            if days.isEmpty { words = n == 1 ? "Every week" : "Every \(n) weeks" }
            else { words = n == 1 ? "Every \(dayList)" : "Every \(n) weeks on \(dayList)" }
        case "monthly":
            let every = n == 1 ? "every month" : "every \(n) months"
            if let p = r.position, !days.isEmpty {
                let weekdaysOnly = Set(r.weekdays) == Set(order.prefix(5))
                words = "The \(position(p)) \(weekdaysOnly ? "weekday" : dayList) of \(every)"
            } else if !r.daysOfMonth.isEmpty {
                words = "\(every.prefix(1).uppercased() + every.dropFirst()) on \(ListFormatter.localizedString(byJoining: r.daysOfMonth.map(dayOfMonth)))"
            } else {
                words = every.prefix(1).uppercased() + every.dropFirst()
            }
        case "yearly":
            words = n == 1 ? "Every year" : "Every \(n) years"
        default:
            return "Repeats"
        }
        if let until = r.until { words += " until \(TodayWords.monthDay(until))" }
        else if let count = r.count { words += ", \(count) times" }
        return words
    }

    /// The weekdays in the household's week order: Sunday first when the week starts on Sunday.
    static func sorted(_ days: [String], weekStarts: String?) -> [String] {
        let first = weekStarts == "sunday" ? 6 : 0
        let week = Array(order[first...] + order[..<first])
        return days.filter { week.contains($0) }.sorted { week.firstIndex(of: $0)! < week.firstIndex(of: $1)! }
    }

    /// "first", "second", "last", "second to last".
    static func position(_ p: Int) -> String {
        switch p {
        case 1: "first"
        case 2: "second"
        case 3: "third"
        case 4: "fourth"
        case 5: "fifth"
        case -1: "last"
        case -2: "second to last"
        default: p > 0 ? "\(p)th" : "\(-p)th to last"
        }
    }

    /// "the 9th", "the 1st", "the 23rd", "the last day".
    static func dayOfMonth(_ d: Int) -> String {
        if d == -1 { return "the last day" }
        if d < 0 { return "\(position(d)) day" }
        let suffix = (11...13).contains(d % 100) ? "th" : [1: "st", 2: "nd", 3: "rd"][d % 10] ?? "th"
        return "the \(d)\(suffix)"
    }

    /// The New event form's choice that saves exactly this rule from this start, or nil when the form can't say it.
    static func choice(_ r: RepeatRule?, start: Day?) -> EventRepeat? {
        guard let r else { return .never }
        guard !r.complicated, r.until == nil, r.count == nil, r.position == nil else { return nil }
        guard r.months.isEmpty || (r.frequency == "yearly" && r.months == [start?.month].compactMap { $0 }) else { return nil }
        let startDay = start.map { order[($0.weekday + 5) % 7] }
        switch (r.frequency, r.interval) {
        case ("daily", 1): return r.weekdays.isEmpty && r.daysOfMonth.isEmpty ? .daily : nil
        case ("weekly", 1), ("weekly", 2):
            guard r.weekdays.isEmpty || r.weekdays == [startDay].compactMap({ $0 }) else { return nil }
            return r.interval == 1 ? .weekly : .fortnightly
        case ("monthly", 1): return r.weekdays.isEmpty && (r.daysOfMonth.isEmpty || r.daysOfMonth == [start?.day].compactMap { $0 }) ? .monthly : nil
        case ("yearly", 1): return r.weekdays.isEmpty && (r.daysOfMonth.isEmpty || r.daysOfMonth == [start?.day].compactMap { $0 }) ? .yearly : nil
        default: return nil
        }
    }
}

// MARK: The strip's week

/// The pinned week strip follows the day at the top of the agenda: its week, and the month named when it isn't
/// this week's.
enum StripWeek {
    static func start(top: Day?, today: Day, weekStarts: String?) -> Day {
        TodayDays.weekStart(of: max(top ?? today, today), weekStarts: weekStarts)
    }

    /// The line over the strip, naming the week it shows: "December 2026", or both ends in full when the week runs
    /// across two months ("November 29 – December 5"), as the Week view's heading does.
    static func title(weekStart: Day) -> String {
        TodayWords.weekTitle(first: weekStart, last: weekStart.adding(days: 6))
    }
}

// MARK: Weeks and months

enum TodayDays {
    /// The household's first day of the week: `sunday` is 1, anything else Monday (2), as the core reads nil.
    static func firstWeekday(_ weekStarts: String?) -> Int { weekStarts == "sunday" ? 1 : 2 }

    /// The first day of the household's week holding `day`.
    static func weekStart(of day: Day, weekStarts: String?) -> Day {
        day.adding(days: -((day.weekday - firstWeekday(weekStarts) + 7) % 7))
    }

    /// The seven days of the week holding `day`.
    static func week(of day: Day, weekStarts: String?) -> [Day] {
        let first = weekStart(of: day, weekStarts: weekStarts)
        return (0..<7).map { first.adding(days: $0) }
    }

    /// The number of days in a month.
    static func daysIn(year: Int, month: Int) -> Int {
        (28...31).last { Day(year: year, month: month, day: $0) != nil } ?? 28
    }

    /// Month's grid: whole weeks from the week holding the 1st to the week holding the last day; days outside the
    /// month are nil.
    static func monthGrid(year: Int, month: Int, weekStarts: String?) -> [[Day?]] {
        guard let first = Day(year: year, month: month, day: 1) else { return [] }
        let last = first.adding(days: daysIn(year: year, month: month) - 1)
        var weeks: [[Day?]] = []
        var start = weekStart(of: first, weekStarts: weekStarts)
        while start <= last {
            weeks.append((0..<7).map { i in
                let d = start.adding(days: i)
                return d.month == month && d.year == year ? d : nil
            })
            start = start.adding(days: 7)
        }
        return weeks
    }

    /// The month before or after.
    static func month(_ year: Int, _ month: Int, adding n: Int) -> (year: Int, month: Int) {
        let index = year * 12 + (month - 1) + n
        return (index / 12, index % 12 + 1)
    }

    /// A day's noon in `zone`: the safe moment to hand a date picker (midnight doesn't exist on some days in some
    /// zones).
    static func noon(_ day: Day, in zone: TimeZone) -> Date {
        WallTime(day: day, hour: 12, minute: 0)?.date(in: zone) ?? day.start(in: zone)
    }
}

// MARK: Placing the agenda on days

enum AgendaPlacing {
    /// The days an item covers on the household's wall: all day, its first to its last day; timed, the day it
    /// starts to the day it ends (ending at midnight is ending the day before).
    static func days(_ item: AgendaItem) -> ClosedRange<Day>? {
        switch (item.startTime, item.endTime) {
        case (.day(let s)?, .day(let e)?):
            let last = e.adding(days: -1)
            return s...max(s, last)
        case (.at(let s)?, .at(let e)?):
            let lastDay = (e.hour == 0 && e.minute == 0 && e.day > s.day) ? e.day.adding(days: -1) : e.day
            return s.day...max(s.day, lastDay)
        case (.at(let s)?, nil): return s.day...s.day
        case (.day(let s)?, nil): return s...s
        default: return nil
        }
    }

    /// The agenda's days from `first` on: each item once, on its first day, or on `first` if it began before; days
    /// with nothing left out; within a day, what began earlier first, then all-day, then by start, keeping the
    /// core's order otherwise.
    static func byDay(_ items: [AgendaItem], from first: Day, through last: Day? = nil) -> [(day: Day, items: [AgendaItem])] {
        var placed: [Day: [AgendaItem]] = [:]
        for item in items {
            guard let span = days(item), span.upperBound >= first else { continue }
            let day = max(span.lowerBound, first)
            if let last, day > last { continue }
            placed[day, default: []].append(item)
        }
        return placed.keys.sorted().map { day in (day, sortedForDay(placed[day] ?? [], day: day)) }
    }

    /// Everything that touches one day, for a day's page and Month's list under the grid.
    static func on(_ day: Day, _ items: [AgendaItem]) -> [AgendaItem] {
        sortedForDay(items.filter { days($0)?.contains(day) == true }, day: day)
    }

    /// Every item under each day it touches (at most 400 days each), sorted as a day shows them: worked out once
    /// per read, so a screen looks a day up instead of placing the whole year again.
    static func index(_ items: [AgendaItem]) -> [Day: [AgendaItem]] {
        var by: [Day: [AgendaItem]] = [:]
        for item in items {
            guard let span = days(item) else { continue }
            var d = span.lowerBound
            for _ in 0..<400 where d <= span.upperBound {
                by[d, default: []].append(item)
                d = d.adding(days: 1)
            }
        }
        for (d, list) in by { by[d] = sortedForDay(list, day: d) }
        return by
    }

    private static func sortedForDay(_ items: [AgendaItem], day: Day) -> [AgendaItem] {
        items.enumerated().sorted { a, b in
            let ka = key(a.element, day), kb = key(b.element, day)
            return ka != kb ? ka < kb : a.offset < b.offset
        }.map(\.element)
    }

    // Began before this day, then all day, then timed by start.
    private static func key(_ item: AgendaItem, _ day: Day) -> Int {
        guard let span = days(item) else { return 3 }
        if span.lowerBound < day { return 0 }
        if item.allDay { return 1 }
        if case .at(let s)? = item.startTime { return 2 * 10_000 + s.hour * 60 + s.minute }
        return 2
    }

    /// What a day's page shows at the top: all-day items, and timed ones that began before the day or run past the
    /// next morning; the rest go on the hours.
    static func isTopOfDay(_ item: AgendaItem, on day: Day) -> Bool {
        if item.allDay { return true }
        guard case .at(let s)? = item.startTime else { return true }
        if s.day < day { return true }
        if case .at(let e)? = item.endTime, TodayWords.crossesMoreThanMidnight(s, e) { return true }
        return false
    }

    /// The minutes since midnight a timed item covers on `day`, cut at the day's end.
    static func minutes(_ item: AgendaItem, on day: Day) -> (start: Int, end: Int)? {
        guard case .at(let s)? = item.startTime, s.day == day else { return nil }
        let start = s.hour * 60 + s.minute
        var end = 24 * 60
        if case .at(let e)? = item.endTime, e.day == day { end = e.hour * 60 + e.minute }
        return (start, max(end, start + 15))
    }

    /// Side by side for overlapping blocks: each item's column and how many columns its cluster has.
    static func columns(_ blocks: [(id: String, start: Int, end: Int)]) -> [String: (column: Int, of: Int)] {
        let sorted = blocks.sorted { ($0.start, $0.end, $0.id) < ($1.start, $1.end, $1.id) }
        var result: [String: (column: Int, of: Int)] = [:]
        var cluster: [(id: String, column: Int)] = []
        var columnEnds: [Int] = []
        var clusterEnd = Int.min
        func close() {
            let n = max(1, columnEnds.count)
            for c in cluster { result[c.id] = (c.column, n) }
            cluster = []
            columnEnds = []
        }
        for b in sorted {
            if b.start >= clusterEnd { close() }
            if let free = columnEnds.firstIndex(where: { $0 <= b.start }) {
                columnEnds[free] = b.end
                cluster.append((b.id, free))
            } else {
                columnEnds.append(b.end)
                cluster.append((b.id, columnEnds.count - 1))
            }
            clusterEnd = max(clusterEnd, b.end)
        }
        close()
        return result
    }
}

// MARK: To-dos

enum TodoWords {
    /// "Every week", "Every 2 weeks", "Every month", "Every 8 weeks", "Every 10 days".
    static func every(_ l: Length) -> String {
        let unit: String
        switch l.unit {
        case .days: unit = "day"
        case .weeks: unit = "week"
        case .months: unit = "month"
        case .years: unit = "year"
        }
        return l.count == 1 ? "Every \(unit)" : "Every \(l.count) \(unit)s"
    }

    /// "The same day as", "The day before", "2 days before", "A week before", "2 weeks before".
    static func before(_ days: Int) -> String {
        switch days {
        case ...0: "The same day as"
        case 1: "The day before"
        case 7: "A week before"
        case let n where n % 7 == 0: "\(n / 7) weeks before"
        default: "\(days) days before"
        }
    }

    /// "the week of November 23" for a target, else "November 23".
    static func next(_ t: DueTodo) -> String? {
        if t.target, let week = t.weekOf { return "the week of \(TodayWords.monthDay(week))" }
        return t.due.map(TodayWords.monthDay)
    }

    /// Why a to-do stopped showing, said with it in All to-dos.
    static func stopped(_ why: TodoStopped) -> String {
        switch why {
        case .eventCancelled: "Its event was cancelled"
        case .eventGone: "Its event is no longer on the calendar"
        case .occurrenceSkipped: "That one was skipped on the calendar"
        case .todoEnded: "What it was before has ended"
        }
    }

    /// A to-do row's second line: "Due today", "By March 31", "2 days before Alex's birthday party", "Every 8
    /// weeks, next the week of November 23". `timing` comes from the to-do's sheet when it's known; `name` gives an
    /// event's or another to-do's title.
    static func line(_ t: DueTodo, timing: Timing?, today: Day, name: (Timing) -> String?) -> String? {
        if let why = t.stopped { return stopped(why) }
        // A day that has passed says so calmly, first in What needs you (docs/app.md, Today): "Was due Sunday".
        if let due = t.due, t.overdue || due < today { return Wording.wasDue(due, today: today) }
        if t.repeats || timing?.repeats == true {
            let every: String? = { if case .repeats(let l, _)? = timing { return TodoWords.every(l) } else { return nil } }()
            guard let next = next(t) else { return every }
            return every.map { "\($0), next \(next)" } ?? "Next \(next)"
        }
        guard let due = t.due else { return nil }
        if due == today { return "Due today" }
        if due == today.adding(days: 1) { return "Due tomorrow" }
        switch timing {
        case .beforeEvent(_, _, let days)?, .beforeTodo(_, let days)?:
            // The day first, so the list says when without opening it: "Wednesday, the day before Swim practice".
            if let what = timing.flatMap(name) { return "\(dayWord(due, today: today)), \(lowerFirst(before(days))) \(what)" }
        default: break
        }
        return "By \(TodayWords.monthDay(due))"
    }

    /// "Wednesday" within the coming week, else "December 8".
    static func dayWord(_ day: Day, today: Day) -> String {
        day > today && day < today.adding(days: 7) ? TodayWords.weekday(day) : TodayWords.monthDay(day)
    }

    private static func lowerFirst(_ s: String) -> String { s.prefix(1).lowercased() + s.dropFirst() }

    /// A to-do for a date on someone's or something's page: "Renew the Skoda's inspection" from "Inspection due"
    /// and "the Skoda" (the name as it reads in a sentence).
    static func renew(_ label: String, thing: String) -> String {
        var what = label.trimmingCharacters(in: .whitespaces)
        for end in [" due", " expires", " until", " Due", " Expires", " Until"] where what.hasSuffix(end) {
            what = String(what.dropLast(end.count))
        }
        let owner = thing.hasSuffix("s") ? thing + "'" : thing + "'s"
        let lowered = what.prefix(1).lowercased() + what.dropFirst()
        return "Renew \(owner) \(lowered)"
    }

    /// "a month from today", "2 weeks from today": how far the next one is counted, said where Skip happens.
    static func fromToday(_ l: Length) -> String {
        let unit: String
        switch l.unit {
        case .days: unit = "day"
        case .weeks: unit = "week"
        case .months: unit = "month"
        case .years: unit = "year"
        }
        return l.count == 1 ? "a \(unit) from today" : "\(l.count) \(unit)s from today"
    }

    /// The timing as a sentence on a to-do's sheet: "Every 8 weeks. Last done October 3, by Jo. Next: the week of
    /// November 23."
    static func sentence(_ sheet: TodoSheet, today: Day, name: (Timing) -> String?, person: (RowID?) -> String?) -> String {
        var parts: [String] = []
        // "By Monday, November 30." kept whole on one line; once the day has passed, "Was due Monday." as the
        // to-do's row says it (Wording.wasDue), also whole on its line (docs/app.md, A to-do's sheet, 2).
        func wasDue(_ due: Day) -> String {
            (Wording.wasDue(due, today: today) + ".").replacingOccurrences(of: " ", with: Wording.nbsp)
        }
        func by(_ due: Day) -> String {
            let open = sheet.due.map { $0.open && !$0.done && $0.stopped == nil } ?? true
            if open, due < today { return wasDue(due) }
            return "By\(Wording.nbsp)\(TodayWords.longDay(due))."
        }
        switch sheet.timing {
        case .none:
            parts.append("No particular day.")
        case .on(let due):
            parts.append(by(due))
        case .beforeEvent(_, _, let days), .beforeTodo(_, let days):
            // The other thing's name in quotes, so a capitalised title reads as a name mid-sentence.
            if let what = name(sheet.timing) { parts.append("\(before(days)) \u{2018}\(what)\u{2019}.") }
            if let due = sheet.due?.due { parts.append(by(due)) }
        case .repeats(let every, _):
            parts.append("\(TodoWords.every(every)).")
            if let last = sheet.ticks.first(where: { !$0.skipped }), let on = last.on {
                let by = person(last.by).map { ", by \($0)" } ?? ""
                parts.append("Last done \(TodayWords.monthDay(on))\(by).")
            }
            if let d = sheet.due, d.open, !d.done, d.stopped == nil, let due = d.due, due < today {
                parts.append(wasDue(due))
            } else if let d = sheet.due, let next = next(d) { parts.append("Next: \(next).") }
        }
        if sheet.timing.repeats == false, case .beforeTodo = sheet.timing, sheet.due?.due == nil {
            parts.append("No date yet.")
        }
        return parts.joined(separator: " ")
    }

    /// The history: "Done October 3, by Jo", "Skipped August 8, by Sam".
    static func history(_ tick: Tick, person: (RowID?) -> String?) -> String {
        let what = tick.skipped ? "Skipped" : "Done"
        let on = tick.on.map { " \(TodayWords.monthDay($0))" } ?? ""
        let by = person(tick.by).map { ", by \($0)" } ?? ""
        return "\(what)\(on)\(by)"
    }

    /// The note after Done: "Done", or for a repeating one "Done. Next: the week of January 25."
    static func doneNote(after: DueTodo?, repeats: Bool) -> String {
        guard repeats, let after, let next = next(after) else { return "Done" }
        return "Done. Next: \(next)."
    }

    /// The note after Skip this time: "Skipped. Next: the week of January 25."
    static func skippedNote(after: DueTodo?, every: Length? = nil) -> String {
        guard let after, let next = next(after) else { return "Skipped" }
        // The gap is counted from the day it was skipped: say so, since it isn't the day it was due.
        if let every, after.target { return "Skipped. Next: \(next), \(fromToday(every))." }
        return "Skipped. Next: \(next)."
    }
}

/// What needs you (section 8): the dated ones from the core's list for this person (showing or overdue, theirs or
/// nobody's), then up to three with no day, at most five rows in all; "3 more" counts what didn't fit.
enum NeedsYou {
    static let most = 5
    static let undatedMost = 3

    static func pick(_ list: [DueTodo]) -> (rows: [DueTodo], more: Int) {
        let open = list.filter { $0.open && !$0.done && $0.stopped == nil }
        let dated = open.filter { $0.due != nil }
        let undated = open.filter { $0.due == nil }.prefix(undatedMost)
        let wanted = dated + undated
        let rows = Array(wanted.prefix(most))
        return (rows, wanted.count - rows.count)
    }
}

/// All to-dos' groups (section 12): "Today" (due today or before), "This week", "Later", "Anytime" (no day), and
/// "Done lately". A to-do that stopped showing stays listed, in the group of its last date, with the reason.
enum TodoGroups {
    enum Group: String, CaseIterable { case today = "Today", thisWeek = "This week", later = "Later", anytime = "Anytime" }

    static func group(_ list: [DueTodo], today: Day, weekStarts: String?) -> [(group: Group, todos: [DueTodo])] {
        let weekEnd = TodayDays.weekStart(of: today, weekStarts: weekStarts).adding(days: 7)
        var groups: [Group: [DueTodo]] = [:]
        for t in list where t.open && !t.done {
            let g: Group
            if let due = t.due {
                g = due <= today ? .today : due < weekEnd ? .thisWeek : .later
            } else {
                g = .anytime
            }
            groups[g, default: []].append(t)
        }
        return Group.allCases.compactMap { g in
            guard let todos = groups[g], !todos.isEmpty else { return nil }
            return (g, todos.sorted { ($0.due ?? .init(year: 9999, month: 12, day: 31)!, $0.title) < ($1.due ?? .init(year: 9999, month: 12, day: 31)!, $1.title) })
        }
    }

    /// The done ones whose latest tick is within the last two weeks, newest first.
    static func doneLately(_ sheets: [TodoSheet], today: Day) -> [TodoSheet] {
        let since = today.adding(days: -14)
        return sheets
            .compactMap { s -> (TodoSheet, Day)? in
                guard let on = s.ticks.first(where: { !$0.skipped })?.on, on >= since else { return nil }
                return (s, on)
            }
            .sorted { $0.1 > $1.1 }
            .map(\.0)
    }
}

/// A done row holds where it was for a moment before the list closes over it (Motion, "Done"): the list as the
/// core now has it, with each held row put back at the place it had.
enum Holding {
    static func merge(_ now: [DueTodo], held: [(todo: DueTodo, index: Int)]) -> [DueTodo] {
        var list = now.filter { t in !held.contains { $0.todo.id == t.id } }
        for h in held.sorted(by: { $0.index < $1.index }) {
            list.insert(h.todo, at: min(max(0, h.index), list.count))
        }
        return list
    }
}

// MARK: Adding

/// The form opens once, including any unusual times and the selected round's people.
/// Only the pickers, focus and presentation of a confirmation belong to a particular device.
struct EventDraft: Equatable, Sendable {
    typealias Clock = (hour: Int, minute: Int)
    var title: String
    var place: String
    var day: Day
    var allDay: Bool
    private var startMinutes: Int
    private var endMinutes: Int
    let extraDays: Int
    var repeats: EventRepeat?
    var forWhom: Set<RowID>

    init(day: Day = .today(in: .current), now: WallTime = WallTime(.now, in: .current),
         editing item: AgendaItem? = nil, appointment: AppointmentDraft? = nil) {
        self.day = item?.startTime?.day ?? day
        title = item?.title ?? appointment?.title ?? ""
        place = item?.place ?? ""
        forWhom = Set(item?.forWhom.map(\.entity) ?? appointment?.whom ?? [])
        allDay = item?.allDay ?? false
        let h = EventTimes.startHour(now: now)
        startMinutes = h * 60
        endMinutes = ((h + 1) % 24) * 60
        if case .at(let s)? = item?.startTime { startMinutes = s.hour * 60 + s.minute }
        if case .at(let e)? = item?.endTime { endMinutes = e.hour * 60 + e.minute }
        extraDays = EventTimes.extraDays(starts: item?.startTime, ends: item?.endTime)
        if let item, item.repeats {
            repeats = RepeatWords.choice(item.repeatRule, start: item.startTime?.day)
        } else {
            repeats = .never
        }
    }

    var start: Clock { (startMinutes / 60, startMinutes % 60) }
    var end: Clock {
        get { (endMinutes / 60, endMinutes % 60) }
        set { endMinutes = newValue.hour * 60 + newValue.minute }
    }
    var crossesMidnight: Bool { EventClock.crossesMidnight(start: start, end: end) }

    mutating func moveStart(to time: Clock) {
        end = EventClock.moveStart(to: time, start: start, end: end)
        startMinutes = time.hour * 60 + time.minute
    }

    private var times: (starts: EventStart, ends: EventStart)? {
        EventTimes.times(day: day, allDay: allDay, start: start, end: end, extraDays: extraDays)
    }

    /// Unrecognized rules survive text and assignment changes. A new time needs an explicit choice.
    func needsRepeatChoice(_ item: AgendaItem?) -> Bool {
        guard repeats == nil, let item, let times else { return false }
        return item.allDay != allDay || item.startTime != times.starts || item.endTime != times.ends
    }

    func missing(_ item: AgendaItem?) -> String? {
        if title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty { return "Give it a title" }
        if needsRepeatChoice(item) { return "Choose how it repeats" }
        return nil
    }

    func event(editing item: AgendaItem?) -> NewEvent? {
        guard missing(item) == nil, let times else { return nil }
        return NewEvent(title: title.trimmingCharacters(in: .whitespacesAndNewlines),
                        starts: times.starts, ends: times.ends, allDay: allDay, timeZone: nil,
                        repeats: repeats?.pattern, place: place.trimmingCharacters(in: .whitespaces).isEmpty ? nil : place)
    }

    func submission(_ review: EventView?, appointment: AppointmentDraft?, delivery: inout EventDelivery) -> EventSubmission? {
        guard let new = event(editing: review?.item) else { return nil }
        if let review { return .edit(EventClock.update(review, new, repeats: repeats, whom: forWhom)) }
        let form = EventCreation(new: new, forWhom: forWhom.sorted(), booking: appointment?.booking)
        return .add(delivery.request(form))
    }
}

enum EventSubmission: Sendable {
    case edit(OwnEventEdit)
    case add(CoreRequest<EventAdded>)

    func save(_ core: Core) async throws -> (entry: EntryID?, added: RowID?) {
        switch self {
        case .edit(let edit):
            return (try await edit.save(core).entry, nil)
        case .add(let request):
            let added = try await core.perform(request)
            return (added.entry, added.event)
        }
    }
}

/// Both Apple editors keep untouched fields and the original series when only the words change.
enum EventClock {
    /// Moving the start keeps the length.
    static func moveStart(to newStart: (hour: Int, minute: Int), start: (hour: Int, minute: Int), end: (hour: Int, minute: Int)) -> (hour: Int, minute: Int) {
        let length = (end.hour * 60 + end.minute - start.hour * 60 - start.minute + 1440) % 1440
        let e = (newStart.hour * 60 + newStart.minute + length) % 1440
        return (e / 60, e % 60)
    }

    /// An end at or before the start is the next day's.
    static func crossesMidnight(start: (hour: Int, minute: Int), end: (hour: Int, minute: Int)) -> Bool {
        end.hour * 60 + end.minute <= start.hour * 60 + start.minute
    }

    static func update(_ view: EventView, _ new: NewEvent, repeats: EventRepeat?, whom: Set<RowID>) -> OwnEventEdit {
        let item = view.item
        return OwnEventEdit(view: view, change: ownChange(item, new, repeats: repeats),
                            whom: whom == Set(item.forWhom.map(\.entity)) ? nil : whom.sorted())
    }

    static func ownChange(_ e: AgendaItem, _ new: NewEvent, repeats: EventRepeat?) -> OwnEventChange {
        var c = OwnEventChange()
        if new.title != e.title { c.title = .set(new.title) }
        if new.place != e.place { c.place = new.place.map { .set($0) } ?? .clear }
        if timeChanged(e, new) {
            c.time = EventTime(starts: new.starts, ends: new.ends, allDay: new.allDay, timeZone: new.timeZone, repeats: new.repeats)
        } else if let r = repeats, r != (e.repeats ? RepeatWords.choice(e.repeatRule, start: e.startTime?.day) : EventRepeat.never) {
            c.repeats = r.pattern.map { .set($0) } ?? .clear
        }
        return c
    }

    static func timeChanged(_ e: AgendaItem, _ new: NewEvent) -> Bool {
        e.allDay != new.allDay || e.startTime != new.starts || e.endTime != new.ends
    }
}

/// New event's Repeats menu, in its words, and the pattern each saves.
enum EventRepeat: String, CaseIterable, Identifiable {
    case never = "Never", daily = "Every day", weekly = "Every week", fortnightly = "Every 2 weeks", monthly = "Every month", yearly = "Every year"
    var id: String { rawValue }

    var pattern: String? {
        switch self {
        case .never: nil
        case .daily: "FREQ=DAILY"
        case .weekly: "FREQ=WEEKLY"
        case .fortnightly: "FREQ=WEEKLY;INTERVAL=2"
        case .monthly: "FREQ=MONTHLY"
        case .yearly: "FREQ=YEARLY"
        }
    }
}

/// New event's times: what it starts with (the next hour, lasting an hour) and what it saves.
enum EventTimes {
    /// The next whole hour after `now`, kept on the same day (11 pm stays at 11 pm).
    static func startHour(now: WallTime) -> Int { min(23, now.hour + 1) }

    /// The event as the core takes it: all day ends the day after; a timed end at or before its start is the next
    /// day's (it crosses midnight). `extraDays` are the days more an edited event runs (an event of several days,
    /// made on a Mac or another calendar), so editing it keeps its length.
    static func times(day: Day, allDay: Bool, start: (hour: Int, minute: Int), end: (hour: Int, minute: Int),
                      extraDays: Int = 0) -> (starts: EventStart, ends: EventStart)? {
        let extra = max(0, extraDays)
        if allDay { return (.day(day), .day(day.adding(days: 1 + extra))) }
        guard let s = WallTime(day: day, hour: start.hour, minute: start.minute) else { return nil }
        let endMinutes = end.hour * 60 + end.minute, startMinutes = start.hour * 60 + start.minute
        let endDay = (endMinutes <= startMinutes ? day.adding(days: 1) : day).adding(days: extra)
        guard let e = WallTime(day: endDay, hour: end.hour, minute: end.minute) else { return nil }
        return (.at(s), .at(e))
    }

    /// How many days more than the form's one an event runs: 0 for one day (or a timed one that crosses one
    /// midnight), 2 for an all-day Friday to Sunday.
    static func extraDays(starts: EventStart?, ends: EventStart?) -> Int {
        guard let starts, let ends else { return 0 }
        var utc = Calendar(identifier: .gregorian)
        utc.timeZone = .gmt
        let span = utc.dateComponents([.day], from: starts.day.start(in: .gmt), to: ends.day.start(in: .gmt)).day ?? 0
        switch (starts, ends) {
        case (.day, .day): return max(0, span - 1)
        case (.at(let s), .at(let e)):
            let wraps = e.hour * 60 + e.minute <= s.hour * 60 + s.minute
            return max(0, span - (wraps ? 1 : 0))
        default: return 0
        }
    }

    /// New event's day taps: Today, Tomorrow, and the next two days.
    static func dayTaps(today: Day) -> [Day] { (0..<4).map { today.adding(days: $0) } }
}

/// New to-do's "When?" choices, turned into the core's timing.
enum TodoWhen: Hashable {
    case none
    case byDay(Day)
    case beforeEvent(event: RowID, occurrence: String?, daysBefore: Int)
    case beforeTodo(todo: RowID, daysBefore: Int)
    case repeats(every: Length, lastDone: Day?, firstDue: Day?)

    /// The core's timing, and the "last done" tick a repeating one is added with.
    var timing: (timing: Timing, lastDone: Day?) {
        switch self {
        case .none: (.none, nil)
        case .byDay(let d): (.on(due: d), nil)
        case .beforeEvent(let e, let occurrence, let days): (.beforeEvent(event: e, occurrence: occurrence.flatMap(EventStart.init), daysBefore: days), nil)
        case .beforeTodo(let t, let days): (.beforeTodo(todo: t, daysBefore: days), nil)
        case .repeats(let every, let last, let first): (.repeats(every: every, firstDue: last == nil ? first : nil), last)
        }
    }

    /// What a to-do's timing is, as New to-do's choices, to fill the form in for Edit. A repeating one's first date
    /// stays; when it was last done is in its ticks, not asked again.
    static func from(_ timing: Timing) -> TodoWhen {
        switch timing {
        case .none: .none
        case .on(let due): .byDay(due)
        case .beforeEvent(let e, let occurrence, let days): .beforeEvent(event: e, occurrence: occurrence?.description, daysBefore: days)
        case .beforeTodo(let t, let days): .beforeTodo(todo: t, daysBefore: days)
        case .repeats(let every, let first): .repeats(every: every, lastDone: nil, firstDue: first)
        }
    }

    /// Whether it will have a day: "Start showing it" is offered, and the first one asks for reminders.
    var hasDay: Bool {
        switch self {
        case .none: false
        case .repeats(_, let last, let first): last != nil || first != nil
        default: true
        }
    }
}

/// New to-do's "How often?" presets, in its words.
enum HowOften: CaseIterable, Identifiable {
    // The common ones first, with Every 6 months its own row; anything else is under Another….
    case week, twoWeeks, month, threeMonths, sixMonths, year
    var id: Self { self }
    var length: Length {
        switch self {
        case .week: Length(1, .weeks)!
        case .twoWeeks: Length(2, .weeks)!
        case .month: Length(1, .months)!
        case .threeMonths: Length(3, .months)!
        case .sixMonths: Length(6, .months)!
        case .year: Length(1, .years)!
        }
    }
    var words: String { TodoWords.every(length) }
}

/// New to-do's "Start showing it": On the day, The day before, A week before (chosen to start), A month before.
enum StartShowing: String, CaseIterable, Identifiable {
    case onTheDay = "On the day", dayBefore = "The day before", weekBefore = "A week before", monthBefore = "A month before"
    var id: String { rawValue }
    var length: Length? {
        switch self {
        case .onTheDay: nil
        case .dayBefore: Length(1, .days)
        case .weekBefore: Length(1, .weeks)
        case .monthBefore: Length(1, .months)
        }
    }
}

/// "Not done after all": the tick or skip to take back, the latest (ticks come latest first), and the button's words.
enum Untick {
    static func latest(_ sheet: TodoSheet) -> Tick? { sheet.ticks.first }

    /// What "Not done after all" takes back: on a one-off, every standing tick (the core keeps each person's tick,
    /// so two can stand), so one tap leaves it not done; on a repeating one, the latest tick or skip.
    static func toTakeBack(_ sheet: TodoSheet) -> [Tick] {
        if sheet.timing.repeats { return latest(sheet).map { [$0] } ?? [] }
        return sheet.ticks.filter { !$0.skipped }
    }

    /// Offered for a one-off that's done, or a repeating one with a tick or skip to take back.
    static func offered(_ sheet: TodoSheet) -> Bool {
        guard !toTakeBack(sheet).isEmpty else { return false }
        return sheet.timing.repeats || sheet.due?.done == true
    }

    static func words(_ sheet: TodoSheet) -> String {
        sheet.timing.repeats && latest(sheet)?.skipped == true ? "Not skipped after all" : "Not done after all"
    }
}

/// A one-off to-do's done state as its sheet shows it: one line ("Done November 23, by Bea and Tom") only while it
/// is done, so a to-do that's due again never shows a stale "Done".
enum DoneLine {
    static func line(_ sheet: TodoSheet, person: (RowID?) -> String?) -> String? {
        guard !sheet.timing.repeats, sheet.due?.done == true else { return nil }
        let ticks = sheet.ticks.filter { !$0.skipped }
        guard let latest = ticks.first else { return nil }
        let names = ticks.compactMap { person($0.by) }.reduce(into: [String]()) { if !$0.contains($1) { $0.append($1) } }
        let on = latest.on.map { " \(TodayWords.monthDay($0))" } ?? ""
        let by = names.isEmpty ? "" : ", by " + ListFormatter.localizedString(byJoining: names.reversed())
        return "Done\(on)\(by)"
    }

    /// The history a sheet lists: a repeating to-do's every tick and skip; a one-off's none (its one line says it).
    static func history(_ sheet: TodoSheet) -> [Tick] { sheet.timing.repeats ? sheet.ticks : [] }

    /// Whether an edit's new timing would leave a done one-off not done (the core counts only ticks made since the
    /// timing was last set): the app asks "Mark it not done?" and otherwise records the ticks again.
    static func editUndoes(_ sheet: TodoSheet, newTiming: Timing) -> Bool {
        !sheet.timing.repeats && sheet.due?.done == true && newTiming != sheet.timing
    }

    /// Everyone who could have done it, the person holding the phone first.
    static func people(_ all: [EntitySummary], me: RowID?) -> [EntitySummary] {
        all.filter { $0.id == me } + all.filter { $0.id != me }
    }
}

/// The agenda's days and the quiet headings before what's further off: the next five weeks day by day, then
/// "Later", and each later month named, so it never jumps from this week to March without saying so.
enum AgendaBreaks {
    enum Entry: Hashable {
        case day(Day)
        case later
        case month(year: Int, month: Int)
    }

    static let nearDays = 35

    static func layout(_ days: [Day], today: Day) -> [Entry] {
        var out: [Entry] = []
        var month: (Int, Int)?
        for d in days {
            if d >= today.adding(days: nearDays) {
                if month == nil { out.append(.later) }
                if month.map({ $0 != (d.year, d.month) }) ?? true {
                    month = (d.year, d.month)
                    out.append(.month(year: d.year, month: d.month))
                }
            }
            out.append(.day(d))
        }
        return out
    }
}

extension Day {
    /// Whole days from this one to another (negative when it's before).
    func distance(to other: Day) -> Int {
        Int((other.start(in: .gmt).timeIntervalSince(start(in: .gmt)) / 86_400).rounded())
    }
}

/// An event row's words, worked out once: the time column, the title, "Until 1 am", who it's for with their faces,
/// the second line, and the first line of the calendar's notes.
struct EventWords: Sendable, Equatable {
    struct Face: Sendable, Equatable {
        let id: RowID
        let name: String
        let picture: String?
    }

    let column: String
    let title: String
    let until: String?
    /// Who it's for, as faces (none for a busy-only calendar).
    let faces: [Face]
    /// "Sam and Theo · Clip Joint Barbers", or nil when there's neither.
    let secondLine: String?
    let notesFirstLine: String?

    init(_ item: AgendaItem, day: Day, face: (RowID) -> Face?) {
        column = TodayWords.column(item)
        title = TodayWords.title(item)
        until = TodayWords.until(item, on: day)
        faces = item.isBusyOnly ? [] : item.forWhom.compactMap { face($0.entity) }
        let place = item.isBusyOnly ? nil : item.place
        secondLine = faces.isEmpty && place == nil ? nil : TodayWords.secondLine(faces.map(\.name), place: place)
        notesFirstLine = item.calendarNotes?.split(whereSeparator: \.isNewline).first.map(String.init)
    }
}

/// The agenda as one flat run of rows, each a single view: the list then makes only the rows on screen, rather than
/// working through a year of days to count them. A day is its heading, what's at its top (all day, carried over),
/// its to-dos, then its timed events.
enum AgendaRows {
    /// Each row with its words already worked out, so a row's body only places them.
    enum Kind: Sendable {
        case later
        case month(year: Int, month: Int, title: String)
        case heading(Day, title: String)
        case event(AgendaItem, day: Day, words: EventWords)
        case todo(DueTodo, day: Day)
    }

    /// A row and its identity, worked out once (the list asks for every row's identity on each change).
    struct Row: Identifiable, @unchecked Sendable {
        let kind: Kind
        /// A day's heading is its `DayAnchor`, for scrolling to it.
        let id: AnyHashable
        /// The day it's under (nil for "Later" and a month's name).
        var day: Day? {
            switch kind {
            case .later, .month: nil
            case .heading(let d, _), .event(_, let d, _), .todo(_, let d): d
            }
        }

        init(_ kind: Kind) {
            self.kind = kind
            switch kind {
            case .later: id = AnyHashable("later")
            case .month(let y, let m, _): id = AnyHashable("month-\(y)-\(m)")
            case .heading(let d, _): id = AnyHashable(DayAnchor(day: d))
            case .event(let item, let d, _): id = AnyHashable(RowKey(day: d, id: item.id))
            case .todo(let t, let d): id = AnyHashable(RowKey(day: d, id: "todo|" + t.id))
            }
        }
    }

    /// An event's or a to-do's place on a day.
    struct RowKey: Hashable {
        let day: Day
        let id: String
    }

    /// The rows through a day: the list holds only so much at once (every change to it goes through every row it
    /// holds), and takes in more as it's scrolled near the end. "Later" or a month's name never ends it.
    static func shown(_ rows: [Row], through last: Day) -> ArraySlice<Row> {
        var end = rows.firstIndex { $0.day.map { $0 > last } ?? false } ?? rows.endIndex
        while end > rows.startIndex, rows[end - 1].day == nil { end -= 1 }
        return rows[..<end]
    }

    /// How far the agenda reaches at first, and each time it takes in more (twice as far again, so a year is reached
    /// in a few steps).
    static let firstReach = 56

    /// The rows for the agenda's layout, with their words. `todos` gives a day's to-dos as shown (Today puts back a
    /// row held after Done); `heading` and `words` a day's heading and an event row's words.
    static func flat(_ layout: [AgendaBreaks.Entry], days: [Day: (items: [AgendaItem], todos: [DueTodo])],
                     todos: (Day, [DueTodo]) -> [DueTodo] = { $1 }, heading: (Day) -> String, words: (AgendaItem, Day) -> EventWords) -> [Row] {
        var out: [Row] = []
        out.reserveCapacity(layout.count * 4)
        for entry in layout {
            switch entry {
            case .later: out.append(Row(.later))
            case .month(let y, let m): out.append(Row(.month(year: y, month: m, title: TodayWords.monthTitle(year: y, month: m))))
            case .day(let d):
                guard let on = days[d] else { continue }
                out.append(Row(.heading(d, title: heading(d))))
                let top = on.items.filter { AgendaPlacing.isTopOfDay($0, on: d) }
                out += top.map { Row(.event($0, day: d, words: words($0, d))) }
                out += todos(d, on.todos).map { Row(.todo($0, day: d)) }
                out += on.items.filter { !AgendaPlacing.isTopOfDay($0, on: d) }.map { Row(.event($0, day: d, words: words($0, d))) }
            }
        }
        return out
    }
}

/// Times picked in five-minute steps: what a picked time becomes, and a time that isn't on a step kept until it's
/// changed.
enum TimeSteps {
    static let minutes = 5

    /// The time to keep after the picker reports `picked`: an unchanged odd time stays as it was.
    static func keep(current: (hour: Int, minute: Int), picked: (hour: Int, minute: Int)) -> (hour: Int, minute: Int) {
        let snapped = (current.hour, current.minute / minutes * minutes)
        return picked == snapped ? current : picked
    }
}

/// When the "Not now" on an offer stops hiding it: a week from the day it was swiped.
enum OfferHiding {
    static func hidden(until: Day?, today: Day) -> Bool { until.map { today < $0 } ?? false }
    static func until(swipedOn today: Day) -> Day { today.adding(days: 7) }
}

/// Where the agenda scrolls to for a day.
struct DayAnchor: Hashable {
    let day: Day
}

/// The eligible events for this round and the follow-up offered after a booking call.
enum Booking {
    static func summary(_ item: AgendaItem?, due: Day?) -> String? {
        guard let item, !item.gone, !item.isBusyOnly, item.status == nil || item.status == "confirmed",
              let due, AgendaPlacing.days(item)?.lowerBound == due else { return nil }
        return TodayWords.booked(item)
    }

    static func week(_ due: DueTodo?, today: Day, weekStarts: String?, selected: Day? = nil) -> Day {
        let around = selected ?? due?.weekOf ?? due?.due ?? today
        return TodayDays.weekStart(of: max(today, around), weekStarts: weekStarts)
    }

    static func events(_ items: [AgendaItem], week: Day, today: Day) -> [AgendaItem] {
        AgendaPlacing.byDay(items, from: max(today, week), through: week.adding(days: 6))
            .flatMap(\.items).filter { !$0.isBusyOnly && !$0.repeats }
    }

    /// Whether ticking this to-do books a repeating one: then "Is it on the calendar?" is asked.
    static func target(_ sheet: TodoSheet, repeats: (RowID) -> Bool) -> RowID? {
        if case .beforeTodo(let target, _) = sheet.timing, repeats(target) { return target }
        return nil
    }
}
