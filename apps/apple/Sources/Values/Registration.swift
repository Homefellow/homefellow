/// Dates and eligible choices returned by the household. The picker keeps
/// an existing expiry intact until the person chooses a new month or year.
struct RegistrationPlan: Codable, Equatable, Sendable {
    struct Month: Codable, Hashable, Sendable {
        let month: Int
        let firstYear: Int

        func accepts(_ year: Int) -> Bool { year >= firstYear }

        func selection(in year: Int?) -> PartialDate? {
            PartialDate(year: year.flatMap { accepts($0) ? $0 : nil } ?? firstYear, month: month, day: nil)
        }
    }

    let due: Day?
    let years: [Int]
    let months: [Month]

    func choice(_ month: Int?) -> Month? { months.first { $0.month == month } }
}
