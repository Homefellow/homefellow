import XCTest
@testable import Homefellow

/// The birthday wheels' year column (Design/DateWheels.swift): "No year" at the top, the wheel starting on a likely
/// year for a child or a grown-up.
final class DateWheelsTests: XCTestCase {
    func testNoYearIsTheTopRowAndTheYearsRunBackFromThisOne() {
        let today = Day(year: 2026, month: 11, day: 24)!
        let rows = DateDraft.birthdayYears(today: today)
        XCTAssertNil(rows.first!, "No year first")
        XCTAssertEqual(rows[1], 2026)
        XCTAssertEqual(rows.last!, 1900)
        XCTAssertEqual(Set(rows.compactMap { $0 }).count, rows.count - 1, "every year once")
    }
}
