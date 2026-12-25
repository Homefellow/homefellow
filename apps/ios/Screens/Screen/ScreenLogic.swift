import Foundation

// The family screen's rules, apart from how it looks (docs/app.md, "The family screen"): which of its four places
// shows, when it rests and when it's night, where the resting words stand, and the grown-up's code. Pure, so the
// tests can walk through a day with no clock and no core.

/// The five places at the foot of the screen.
enum ScreenPlace: String, CaseIterable, Identifiable, Sendable {
    case today, week, month, chores, lists

    var id: String { rawValue }

    var title: String {
        switch self {
        case .today: "Today"
        case .week: "Week"
        case .month: "Month"
        case .chores: "Chores"
        case .lists: "Lists"
        }
    }

    /// Its symbol in the nav at the foot.
    var symbol: String {
        switch self {
        case .today: "calendar.day.timeline.left"
        case .week: "rectangle.split.3x1"
        case .month: "calendar"
        case .chores: "star"
        case .lists: "checklist"
        }
    }
}

/// Pure calendar month-grid math for the Family Screen's Month view.
enum ScreenMonthGrid {
    static let monthNames = [
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    ]

    /// Shifts `(year, month)` by `delta` months (positive or negative).
    static func shift(year: Int, month: Int, by delta: Int) -> (year: Int, month: Int) {
        let total = year * 12 + (month - 1) + delta
        let y = total >= 0 ? total / 12 : (total - 11) / 12
        let m = ((total % 12) + 12) % 12 + 1
        return (y, m)
    }

    /// Short weekday headers in the household's week-start order.
    static func headers(weekStartsMonday: Bool) -> [String] {
        weekStartsMonday ? ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
                         : ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
    }

    /// Full grid of `Day` cells covering `(year, month)` as complete 7-day weeks (35 or 42 cells).
    static func days(year: Int, month: Int, weekStartsMonday: Bool) -> [Day] {
        guard let first = Day(year: year, month: month, day: 1) else { return [] }
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone(secondsFromGMT: 0)!
        let firstDate = first.start(in: cal.timeZone)
        let weekday = cal.component(.weekday, from: firstDate) // 1 = Sun ... 7 = Sat
        let lead = weekStartsMonday ? (weekday + 5) % 7 : (weekday - 1)
        let count = cal.range(of: .day, in: .month, for: firstDate)?.count ?? 30
        let totalCells = ((lead + count + 6) / 7) * 7
        return (0..<totalCells).map { first.adding(days: $0 - lead) }
    }

    /// Display heading for a month: `"November"` in the current year, `"January 2027"` otherwise.
    static func title(year: Int, month: Int, todayYear: Int) -> String {
        let name = monthNames[max(0, min(11, month - 1))]
        return year == todayYear ? name : "\(name) \(year)"
    }
}

/// How the screen is now: awake (someone is using it, or did a moment ago), resting (untouched for a while: the
/// time and what's next, moving now and then), or night (very dark, a dim clock).
enum ScreenRest: Equatable, Sendable {
    case awake
    case resting
    case night
}

/// A time of day, in minutes from midnight: 21:00 is 1260.
struct DayMinute: Hashable, Comparable, Sendable, CustomStringConvertible {
    let minutes: Int

    init(_ hour: Int, _ minute: Int = 0) { minutes = ((hour * 60 + minute) % 1440 + 1440) % 1440 }

    init(_ date: Date, calendar: Calendar) {
        let c = calendar.dateComponents([.hour, .minute], from: date)
        self.init(c.hour ?? 0, c.minute ?? 0)
    }

    static func < (a: DayMinute, b: DayMinute) -> Bool { a.minutes < b.minutes }

    var description: String { String(format: "%02d:%02d", minutes / 60, minutes % 60) }
}

/// A screen's own times, set on a phone: how long untouched before it rests, and its night.
struct ScreenTimes: Equatable, Sendable {
    /// Untouched this long, it rests.
    var restsAfter: TimeInterval = 5 * 60
    /// Its night, from and to (wrapping past midnight); `nil` for no night.
    var nightFrom: DayMinute? = DayMinute(21)
    var nightTo: DayMinute? = DayMinute(6, 30)

    /// Whether a time of day is in the night.
    func isNight(_ m: DayMinute) -> Bool {
        guard let from = nightFrom, let to = nightTo, from != to else { return false }
        return from < to ? (m >= from && m < to) : (m >= from || m < to)
    }
}

enum ScreenRules {
    /// How the screen is at `now`, last touched at `lastTouch`. Touched lately, it's awake even at night (a
    /// dimmed Today); untouched past `restsAfter`, it rests, or at night goes dark.
    static func rest(now: Date, lastTouch: Date, times: ScreenTimes, calendar: Calendar) -> ScreenRest {
        let untouched = now.timeIntervalSince(lastTouch)
        if untouched < times.restsAfter { return .awake }
        return times.isNight(DayMinute(now, calendar: calendar)) ? .night : .resting
    }

    /// Whether the screen is awake in the night: Today, dimmed and dark.
    static func dimmed(now: Date, times: ScreenTimes, calendar: Calendar) -> Bool {
        times.isNight(DayMinute(now, calendar: calendar))
    }

    /// When `rest` may next give another answer: the end of the untouched time, or the night's next edge,
    /// whichever comes first after `now`. The screen looks again then, and does no work between.
    static func nextChange(now: Date, lastTouch: Date, times: ScreenTimes, calendar: Calendar) -> Date {
        var candidates: [Date] = []
        let restAt = lastTouch.addingTimeInterval(times.restsAfter)
        if restAt > now { candidates.append(restAt) }
        for edge in [times.nightFrom, times.nightTo].compactMap({ $0 }) {
            if let next = calendar.nextDate(after: now, matching: DateComponents(hour: edge.minutes / 60, minute: edge.minutes % 60),
                                            matchingPolicy: .nextTime) {
                candidates.append(next)
            }
        }
        return candidates.min() ?? now.addingTimeInterval(60)
    }

    /// How often the resting words move to a new place: every few minutes, so nothing stays lit in one place on an
    /// OLED screen; at night more slowly.
    static func driftEvery(_ rest: ScreenRest) -> TimeInterval { rest == .night ? 6 * 60 : 3 * 60 }

    /// Where the resting words stand, as one of five places (the four corners and the middle), by how long it has
    /// rested. Never the same place twice running.
    static func driftSpot(restingSince: Date, now: Date, rest: ScreenRest) -> Int {
        let step = Int(max(0, now.timeIntervalSince(restingSince)) / driftEvery(rest))
        // Night starts in the middle; resting starts at the lower left, under the painting's sky.
        let start = rest == .night ? 4 : 2
        return (start + step) % 5
    }

    /// The four corners and the middle, as fractions of the room the words have to move in.
    static func spot(_ index: Int) -> (x: Double, y: Double) {
        switch index % 5 {
        case 0: (0, 0)
        case 1: (1, 0)
        case 2: (0, 1)
        case 3: (1, 1)
        default: (0.5, 0.5)
        }
    }
}

// MARK: The grown-ups' code

/// The grown-ups' four digits, for what a screen can do only with one (taking a star back, marking a reward given).
/// Set on a phone; the core keeps it as a hash, checks it, and makes the keypad wait after five wrong tries.
enum GrownUpCode {
    static let digits = 4
}

// MARK: Ticking

enum ChoreRules {
    /// A chore ticked by mistake can be unticked without a grown-up for this long (the core allows ten seconds).
    static let undoWindow: TimeInterval = 5

    /// Whether unticking a chore ticked at `tickedAt` (here, on this screen) needs the grown-up's code.
    static func untickNeedsCode(tickedHere: Date?, now: Date) -> Bool {
        guard let at = tickedHere else { return true }
        return now.timeIntervalSince(at) >= undoWindow
    }

    /// A child's stars towards a goal: everything ticked, less what earlier rewards used, never below none.
    static func stars(earned: Int, used: Int) -> Int { max(0, earned - used) }

    /// Whether a goal was reached by the stars just earned: below it before, at or past it now.
    static func reachedNow(before: Int, after: Int, goal: Int) -> Bool { goal > 0 && before < goal && after >= goal }
}
