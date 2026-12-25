import Foundation

/// One word in a list: what's stored, and what's shown.
struct Choice: Codable, Hashable, Identifiable, Sendable {
    let id: String
    let label: String
}

/// The core pairs an editable part with its work type and exact shopping text.
struct HouseholdSupply: Codable, Hashable, Identifiable, Sendable {
    let detail: String
    let label: String
    let locationDetail: String?
    let work: String?
    let item: String?
    var id: String { detail }
}

/// The core selects the work applicable to this kind and sorts records newest first.
struct ServiceHistory: Codable, Hashable, Sendable {
    let options: [Choice]
    let records: [ServiceRecord]
    var reminders: [ServiceReminder]? = nil
}

/// A snapshot of an existing repeating to-do. Rust validates it again on save.
struct ServiceReminder: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let title: String
    let every: Length
    let due: Day?
    let earliest: Day?

    /// Preview only. The core computes the actual next target from the saved tick.
    func next(after day: Day) -> Day? {
        let unit: Calendar.Component = switch every.unit {
        case .days: .day
        case .weeks: .weekOfYear
        case .months: .month
        case .years: .year
        }
        guard let date = Day.utc.date(byAdding: unit, value: every.count, to: day.start(in: .gmt)) else { return nil }
        let next = Day(date, in: .gmt)
        return next.year <= 9999 ? next : nil
    }
}

struct ServiceRecord: Codable, Hashable, Identifiable, Sendable {
    let id: RowID
    let work: String
    let on: PartialDate?
    let odometer: Int?
    let unit: String?
    let note: String?
    var workLabel: String? = nil
    var editRevision: String? = nil
}

struct ServiceDraft: Codable, Hashable, Sendable {
    var work: [String]
    var on: PartialDate?
    var odometer: Int?
    var unit: String?
    var note: String?
    var complete: [ServiceReminder]? = nil
}
