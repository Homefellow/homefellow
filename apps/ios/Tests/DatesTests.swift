import XCTest
@testable import Homefellow

/// The core's dates as Swift types: each reads back exactly as written, and nonsense is refused.
final class DatesTests: XCTestCase {
    func testRoundTrips() {
        for text in ["2026-11-24", "2024-02-29"] { XCTAssertEqual(Day(text)?.description, text) }
        for text in ["--03-03", "2022-06", "2019", "2018-05-09"] { XCTAssertEqual(PartialDate(text)?.description, text) }
        XCTAssertEqual(WallTime("2026-11-26T09:00")?.description, "2026-11-26T09:00")
        XCTAssertEqual(Length("P8W")?.description, "P8W")
        XCTAssertEqual(Moment("2026-11-20T14:02:07.120Z")?.description, "2026-11-20T14:02:07.120Z")
    }

    func testNonsenseIsRefused() {
        for text in ["2026-02-30", "26-11-24", "2026-1-24", ""] { XCTAssertNil(Day(text), text) }
        for text in ["--02-30", "2022-13", "--3-3"] { XCTAssertNil(PartialDate(text), text) }
        XCTAssertNil(WallTime("2026-11-26T24:00"))
        XCTAssertNil(Length("P0W"))
        XCTAssertNil(Length("P10000D"))
    }

    func testDaysMove() {
        XCTAssertEqual(Day("2026-12-31")!.adding(days: 1).description, "2027-01-01")
        XCTAssertEqual(Day("2026-11-22")!.weekday, 1, "a Sunday")
    }
}
