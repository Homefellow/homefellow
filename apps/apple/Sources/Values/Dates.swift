import Foundation

// The core's dates and times (docs/formats.md section 1) as Swift types, each read and written in exactly the
// core's text form. A day is a day; a wall time has a zone beside it; a moment is exact; a birthday may lack a
// year. "Today" is always the household's, in its zone.

/// A row's id: 32 lower-case hex characters, or `household` for the household's one row.
typealias RowID = String
/// An entry's id, to undo it by.
typealias EntryID = String

/// A whole day, `2026-11-24`.
struct Day: Hashable, Comparable, Codable, Sendable, CustomStringConvertible {
    let year: Int
    let month: Int
    let day: Int

    init?(year: Int, month: Int, day: Int) {
        var c = DateComponents(year: year, month: month, day: day)
        c.calendar = Self.utc
        guard (0...9999).contains(year), c.isValidDate else { return nil }
        self.year = year
        self.month = month
        self.day = day
    }

    /// Reads `YYYY-MM-DD`, and only that.
    init?(_ text: String) {
        let p = text.split(separator: "-", omittingEmptySubsequences: false)
        guard p.count == 3, p[0].count == 4, p[1].count == 2, p[2].count == 2,
              let y = Int(p[0]), let m = Int(p[1]), let d = Int(p[2]) else { return nil }
        self.init(year: y, month: m, day: d)
    }

    /// The day `date` falls on in `zone`.
    init(_ date: Date, in zone: TimeZone) {
        let c = Self.calendar(zone).dateComponents([.year, .month, .day], from: date)
        year = c.year ?? 1970
        month = c.month ?? 1
        day = c.day ?? 1
    }

    /// Today in `zone`: the household's today when given the household's zone.
    static func today(in zone: TimeZone) -> Day { Day(.now, in: zone) }

    var description: String { String(format: "%04d-%02d-%02d", year, month, day) }

    /// Midnight at the start of this day in `zone`.
    func start(in zone: TimeZone) -> Date {
        Self.calendar(zone).date(from: DateComponents(year: year, month: month, day: day)) ?? .distantPast
    }

    /// The day `n` days later (or earlier).
    func adding(days n: Int) -> Day {
        let d = Self.utc.date(byAdding: .day, value: n, to: start(in: .gmt)) ?? .distantPast
        return Day(d, in: .gmt)
    }

    /// 1 is Sunday, 7 Saturday.
    var weekday: Int { Self.utc.component(.weekday, from: start(in: .gmt)) }

    static func < (a: Day, b: Day) -> Bool { (a.year, a.month, a.day) < (b.year, b.month, b.day) }

    init(from decoder: Decoder) throws {
        let text = try decoder.singleValueContainer().decode(String.self)
        guard let d = Day(text) else { throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "not a day: \(text)")) }
        self = d
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(description)
    }

    static let utc = calendar(.gmt)
    static func calendar(_ zone: TimeZone) -> Calendar {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = zone
        return c
    }
}

/// A date that may lack its year or its day: a birthday (`--03-03`), born (`2022-06`), installed (`2019`).
struct PartialDate: Hashable, Codable, Sendable, CustomStringConvertible {
    let year: Int?
    let month: Int?
    let day: Int?

    /// A birthday with or without a year.
    static func birthday(month: Int, day: Int, year: Int?) -> PartialDate? {
        PartialDate(year: year, month: month, day: day)
    }

    init?(year: Int?, month: Int?, day: Int?) {
        switch (year, month, day) {
        case let (y?, m?, d?): guard Day(year: y, month: m, day: d) != nil else { return nil }
        case let (nil, m?, d?): guard Day(year: 2000, month: m, day: d) != nil else { return nil }
        case let (y?, m?, nil): guard (0...9999).contains(y), (1...12).contains(m) else { return nil }
        case let (y?, nil, nil): guard (0...9999).contains(y) else { return nil }
        default: return nil
        }
        self.year = year
        self.month = month
        self.day = day
    }

    init?(_ text: String) {
        if text.hasPrefix("--") {
            let p = text.dropFirst(2).split(separator: "-")
            guard text.count == 7, p.count == 2, let m = Int(p[0]), let d = Int(p[1]) else { return nil }
            self.init(year: nil, month: m, day: d)
            return
        }
        let p = text.split(separator: "-", omittingEmptySubsequences: false)
        guard let y = p.first.flatMap({ $0.count == 4 ? Int($0) : nil }) else { return nil }
        switch p.count {
        case 1: self.init(year: y, month: nil, day: nil)
        case 2: guard p[1].count == 2, let m = Int(p[1]) else { return nil }; self.init(year: y, month: m, day: nil)
        case 3: guard let d = Day(text) else { return nil }; self.init(year: d.year, month: d.month, day: d.day)
        default: return nil
        }
    }

    var description: String {
        switch (year, month, day) {
        case let (y?, m?, d?): String(format: "%04d-%02d-%02d", y, m, d)
        case let (nil, m?, d?): String(format: "--%02d-%02d", m, d)
        case let (y?, m?, nil): String(format: "%04d-%02d", y, m)
        case let (y?, nil, nil): String(format: "%04d", y)
        default: ""
        }
    }

    init(from decoder: Decoder) throws {
        let text = try decoder.singleValueContainer().decode(String.self)
        guard let d = PartialDate(text) else { throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "not a date: \(text)")) }
        self = d
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(description)
    }
}

/// A time on the wall with no zone, `2026-11-26T09:00`: an event's time, read in its `time_zone`.
struct WallTime: Hashable, Comparable, Codable, Sendable, CustomStringConvertible {
    let day: Day
    let hour: Int
    let minute: Int

    init?(day: Day, hour: Int, minute: Int) {
        guard (0...23).contains(hour), (0...59).contains(minute) else { return nil }
        self.day = day
        self.hour = hour
        self.minute = minute
    }

    init?(_ text: String) {
        let p = text.split(separator: "T")
        guard p.count == 2, let d = Day(String(p[0])), p[1].count == 5 else { return nil }
        let hm = p[1].split(separator: ":")
        guard hm.count == 2, let h = Int(hm[0]), let m = Int(hm[1]) else { return nil }
        self.init(day: d, hour: h, minute: m)
    }

    /// The wall time `date` shows in `zone`.
    init(_ date: Date, in zone: TimeZone) {
        let c = Day.calendar(zone).dateComponents([.year, .month, .day, .hour, .minute], from: date)
        day = Day(date, in: zone)
        hour = c.hour ?? 0
        minute = c.minute ?? 0
    }

    var description: String { "\(day)T" + String(format: "%02d:%02d", hour, minute) }

    /// The exact moment this wall time is in `zone` (a skipped hour moves on; a repeated one takes the first).
    func date(in zone: TimeZone) -> Date {
        Day.calendar(zone).date(from: DateComponents(year: day.year, month: day.month, day: day.day, hour: hour, minute: minute)) ?? .distantPast
    }

    static func < (a: WallTime, b: WallTime) -> Bool { (a.day, a.hour, a.minute) < (b.day, b.hour, b.minute) }

    init(from decoder: Decoder) throws {
        let text = try decoder.singleValueContainer().decode(String.self)
        guard let w = WallTime(text) else { throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "not a wall time: \(text)")) }
        self = w
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(description)
    }
}

/// When an event starts or ends: a day (all day) or a wall time.
enum EventStart: Hashable, Codable, Sendable, CustomStringConvertible {
    case day(Day)
    case at(WallTime)

    init?(_ text: String) {
        if let w = WallTime(text) { self = .at(w) } else if let d = Day(text) { self = .day(d) } else { return nil }
    }

    var day: Day {
        switch self {
        case .day(let d): d
        case .at(let w): w.day
        }
    }

    var description: String {
        switch self {
        case .day(let d): d.description
        case .at(let w): w.description
        }
    }

    init(from decoder: Decoder) throws {
        let text = try decoder.singleValueContainer().decode(String.self)
        guard let s = EventStart(text) else { throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "not an event time: \(text)")) }
        self = s
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(description)
    }
}

/// An exact moment, written in UTC to the millisecond: `2026-11-20T14:02:07.120Z`.
struct Moment: Hashable, Comparable, Codable, Sendable, CustomStringConvertible {
    let date: Date

    init(_ date: Date) {
        // To the millisecond, as the core keeps it.
        self.date = Date(timeIntervalSince1970: (date.timeIntervalSince1970 * 1000).rounded(.down) / 1000)
    }

    init?(_ text: String) {
        guard text.hasSuffix("Z"), let d = Self.reader.date(from: text) else { return nil }
        self.init(d)
    }

    var description: String { Self.writer.string(from: date) }

    static func < (a: Moment, b: Moment) -> Bool { a.date < b.date }

    init(from decoder: Decoder) throws {
        let text = try decoder.singleValueContainer().decode(String.self)
        guard let m = Moment(text) else { throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "not a moment: \(text)")) }
        self = m
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(description)
    }

    nonisolated(unsafe) private static let writer: ISO8601DateFormatter = {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        f.timeZone = .gmt
        return f
    }()
    nonisolated(unsafe) private static let reader = writer
}

/// A length of time: one unit and a count from 1 to 9,999 (`P8W`, `P2D`, `P3M`, `P1Y`).
struct Length: Hashable, Codable, Sendable, CustomStringConvertible {
    enum Unit: String, Codable, Sendable { case days = "D", weeks = "W", months = "M", years = "Y" }
    let count: Int
    let unit: Unit

    init?(_ count: Int, _ unit: Unit) {
        guard (1...9999).contains(count) else { return nil }
        self.count = count
        self.unit = unit
    }

    init?(_ text: String) {
        guard text.hasPrefix("P"), let last = text.last, let unit = Unit(rawValue: String(last)),
              let n = Int(text.dropFirst().dropLast()) else { return nil }
        self.init(n, unit)
    }

    var description: String { "P\(count)\(unit.rawValue)" }

    init(from decoder: Decoder) throws {
        let text = try decoder.singleValueContainer().decode(String.self)
        guard let l = Length(text) else { throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "not a length: \(text)")) }
        self = l
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        try c.encode(description)
    }
}
