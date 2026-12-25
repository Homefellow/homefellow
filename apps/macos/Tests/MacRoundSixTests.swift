import XCTest
@testable import Homefellow

// Round six: an hour grid opens with its hour's label whole under the rows pinned over it.

@MainActor
final class MacRoundSixTests: XCTestCase {
    func testAnHourRowLandsItsRoomBelowTheScrollsTop() {
        let viewport: CGFloat = 500, row = MacDayView.hourHeight
        let anchor = MacHourAnchors.anchor(viewport: viewport, row: row)
        // scrollTo lines the row's point at anchor.y up with the scroll's point at anchor.y.
        let rowTop = anchor.y * viewport - anchor.y * row
        XCTAssertEqual(rowTop, MacHourAnchors.room, accuracy: 0.001)
        XCTAssertGreaterThanOrEqual(MacHourAnchors.room, 8, "room for the label drawn 8 pt above its line")
    }

    func testAScrollTooShortForTheRoomTakesTheTop() {
        XCTAssertEqual(MacHourAnchors.anchor(viewport: 40, row: MacDayView.hourHeight), .top)
    }

    func testLateInTheDayTheGridOpensOnAnHourItCanShowWhole() {
        let row = MacDayView.hourHeight
        // A week (0 to 24) in a 550 pt scroll: the foot stops the scroll short of the late hours.
        let latest = MacHourAnchors.latest(first: 0, bottom: MacSpace.xl, viewport: 550, row: row)
        let reach = MacHourAnchors.room + 24 * row + MacSpace.xl - 550
        XCTAssertLessThanOrEqual(CGFloat(latest) * row, reach, "its row can be placed")
        XCTAssertGreaterThan(CGFloat(latest + 1) * row, reach, "the next can't")
        // At 9 pm with nothing on, it opens no later than that.
        XCTAssertEqual(MacDayView.startHour(spans: [], nowMinutes: 21 * 60, inSight: 10, latest: latest), min(20, latest))
        // And an event ending on that hour still isn't left as a sliver over it.
        let sliver = MacDayView.startHour(spans: [(start: (latest - 1) * 60, end: latest * 60)], nowMinutes: 22 * 60, inSight: 5, latest: latest)
        XCTAssertEqual(sliver, latest - 1)
    }
}
