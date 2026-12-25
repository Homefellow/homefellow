import Foundation

/// What the wheels hold, any part not chosen.
struct DateDraft: Equatable {
    var month: Int?
    var day: Int?
    var year: Int?

    /// Which parts must be chosen.
    enum Mode: Equatable {
        /// Month and day; the year may be left as "No year".
        case birthday
        /// A year; the month and the day may be left out (the day only with a month).
        case partial
    }

    init(month: Int? = nil, day: Int? = nil, year: Int? = nil) {
        self.month = month
        self.day = day
        self.year = year
    }

    init(_ p: PartialDate?) {
        self.init(month: p?.month, day: p?.day, year: p?.year)
    }

    /// The birthday wheels' start (docs/app.md section 2): the current month and today's day, no year, so the date
    /// they start on is one tap.
    static func birthdayStart(today: Day) -> DateDraft { DateDraft(month: today.month, day: today.day, year: nil) }

    /// The month's name: "March".
    static func monthName(_ m: Int) -> String {
        let names = DateFormatter().standaloneMonthSymbols ?? []
        return names.indices.contains(m - 1) ? names[m - 1] : ""
    }

    /// A birthday's year column, top to bottom: "No year" first, then this year and back.
    static func birthdayYears(today: Day, child: Bool = false) -> [Int?] {
        [nil] + Array(stride(from: today.year, through: 1900, by: -1)).map(Optional.some)
    }


    /// The date the wheels say, or nil while it isn't a whole answer for the mode.
    func date(_ mode: Mode) -> PartialDate? {
        switch mode {
        case .birthday:
            guard let month, let day else { return nil }
            return PartialDate(year: year, month: month, day: day)
        case .partial:
            guard let year else { return nil }
            guard let month else { return PartialDate(year: year, month: nil, day: nil) }
            return PartialDate(year: year, month: month, day: day)
        }
    }

    /// How many days a month has; February has 29 when there's no year (a birthday may be February 29).
    static func days(month: Int?, year: Int?) -> Int {
        guard let month, (1...12).contains(month) else { return 31 }
        if month == 2 {
            guard let year else { return 29 }
            return (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 ? 29 : 28
        }
        return [4, 6, 9, 11].contains(month) ? 30 : 31
    }

    /// A day the month or year no longer has is taken back.
    mutating func fit() {
        if let d = day, d > Self.days(month: month, year: year) { day = nil }
        if month == nil, day != nil { day = nil }
    }
}
