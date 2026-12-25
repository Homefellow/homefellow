import XCTest
@testable import Homefellow

// Round four's layout rules: the month's cells never break a word, its column's times stay on one
// line, and a popover from a row hangs from the row's edge on the side with room.

final class MacRoundFourLayoutTests: XCTestCase {

    // MARK: The month

    func testTheMonthsCellsDropToDotsBelowAWordsWidth() {
        XCTAssertTrue(MacMonthCell.showsTitles(gridWidth: 732), "1280: about 104 pt a day, titles")
        XCTAssertFalse(MacMonthCell.showsTitles(gridWidth: 352), "900: about 50 pt a day, dots")
        XCTAssertFalse(MacMonthCell.showsTitles(gridWidth: 212), "760")
    }

    @MainActor
    func testTheMonthsColumnFitsItsLongestTime() {
        XCTAssertEqual(MacAgendaEventRow.timeColumn(fitting: []), MacAgendaEventRow.timeColumn)
        XCTAssertEqual(MacAgendaEventRow.timeColumn(fitting: ["9 to 10 am"]), MacAgendaEventRow.timeColumn, "the agenda's own")
        let wide = MacAgendaEventRow.timeColumn(fitting: ["9 to 10 am", "4:30 to 5:15 pm"])
        XCTAssertGreaterThan(wide, MacAgendaEventRow.timeColumn, "4:30 to 5:15 pm on one line")
        XCTAssertLessThanOrEqual(wide, 112)
    }

    // MARK: Popovers below Large

    func testAPopoverFromTheTrailingColumnOpensLeadingFromTheRowsEdge() {
        // 900: the place is 672 wide; This week's Dentist row runs from 348 to 656.
        let row = CGRect(x: 348, y: 200, width: 308, height: 50)
        let hang = MacPopAnchor.hang(from: CGPoint(x: 500, y: 220), rows: [row], width: 672)
        XCTAssertEqual(hang?.at, CGPoint(x: 348, y: 220))
        XCTAssertEqual(hang?.leading, true)
    }

    func testAPopoverFromTheLeadingColumnOpensTrailingFromTheRowsEdge() {
        let row = CGRect(x: 24, y: 120, width: 308, height: 50)
        let hang = MacPopAnchor.hang(from: CGPoint(x: 100, y: 140), rows: [row], width: 760)
        XCTAssertEqual(hang?.at, CGPoint(x: 332, y: 140))
        XCTAssertEqual(hang?.leading, false)
    }

    func testAPopoverOpeningTrailingEndsInsideThePlace() {
        // 900: What needs you's row ends at 324; a 340 pt popover from there would pass the place's edge (672).
        let row = CGRect(x: 24, y: 120, width: 300, height: 50)
        XCTAssertEqual(MacPopAnchor.hang(from: CGPoint(x: 100, y: 140), rows: [row], width: 672)?.at.x, 316)
    }

    func testAPopoverMovesUpItsRowToEndInsideTheWindow() {
        // 900 × 700: a 560 pt popover from a row low in the place hangs from the row's top rather than its middle.
        let row = CGRect(x: 348, y: 440, width: 308, height: 56)
        let hang = MacPopAnchor.hang(from: CGPoint(x: 500, y: 468), rows: [row], width: 672, height: 700, popover: 560)
        XCTAssertEqual(hang?.at.y, 448, "the row's top, never above it")
        // High in the place it stays where the row was clicked.
        let high = CGRect(x: 348, y: 120, width: 308, height: 56)
        XCTAssertEqual(MacPopAnchor.hang(from: CGPoint(x: 500, y: 150), rows: [high], width: 672, height: 700, popover: 560)?.at.y, 150)
    }

    func testAPopoverOffARowOpensTowardTheRoom() {
        XCTAssertEqual(MacPopAnchor.hang(from: CGPoint(x: 600, y: 40), rows: [], width: 672)?.leading, true)
        XCTAssertEqual(MacPopAnchor.hang(from: CGPoint(x: 60, y: 40), rows: [], width: 672)?.leading, false)
        XCTAssertNil(MacPopAnchor.hang(from: nil, rows: [], width: 672), "from the toolbar's edge")
    }
}
