import XCTest
@testable import Homefellow

// Round three's layout rules: where the day and the week open so no block peeks in as a sliver,
// narrow week blocks, the month's column reading on, Home's columns ending on one line, and the toolbar's search
// beside the inspector.

final class MacRoundThreeLayoutTests: XCTestCase {

    // MARK: The day's and the week's first hour

    func testAnotherDayOpensOnItsFirstEvent() {
        XCTAssertEqual(MacDayView.startHour(spans: [(start: 600, end: 660), (start: 540, end: 600)], nowMinutes: nil), 9)
        XCTAssertEqual(MacDayView.startHour(spans: [], nowMinutes: nil), MacTimeline.firstHour)
    }

    func testTodayOpensAnHourBeforeNow() {
        // 12:20 with nothing on: from 11.
        XCTAssertEqual(MacDayView.startHour(spans: [], nowMinutes: 740), 11)
        // 9:40 pm: the 9 am Dentist and now can't both be in sight; from 8 pm.
        XCTAssertEqual(MacDayView.startHour(spans: [(start: 540, end: 600)], nowMinutes: 1300), 20)
    }

    func testTodayOpensOnTheMorningsFirstEventWhileNowStaysInSight() {
        // 3:50 pm: from the 9 am Dentist, rather than leaving it above with no hint (round four, mac-r3n005).
        XCTAssertEqual(MacDayView.startHour(spans: [(start: 540, end: 600), (start: 1020, end: 1080)], nowMinutes: 950), 9)
        // 12:20: from 9, not 11.
        XCTAssertEqual(MacDayView.startHour(spans: [(start: 540, end: 600)], nowMinutes: 740), 9)
    }

    func testTodayTakesInWholeABlockThatWouldPeekIn() {
        // 11:50: an hour before is 10, and the Dentist (9 to 10) would show as a sliver over 10 am: from 9.
        XCTAssertEqual(MacDayView.startHour(spans: [(start: 540, end: 600), (start: 1020, end: 1080)], nowMinutes: 710), 9)
        // One still on (8:30 to 11) is taken in from its own hour.
        XCTAssertEqual(MacDayView.startHour(spans: [(start: 510, end: 660)], nowMinutes: 710), 8)
        // Taking one in can bring another to the top edge: that one too (Thursday's 10 to 11, then Wednesday's 9 to 10).
        XCTAssertEqual(MacDayView.startHour(spans: [(start: 600, end: 660), (start: 540, end: 600)], nowMinutes: 770), 9)
        // Just after midnight there's no hour before.
        XCTAssertEqual(MacDayView.startHour(spans: [], nowMinutes: 20), 0)
    }

    // MARK: The week's blocks

    func testANarrowBlockShowsItsTitleAlone() {
        XCTAssertFalse(MacTimeBlock.showsTime(width: 84), "a week at 900 or 760: the title whole, the time in its help")
        XCTAssertTrue(MacTimeBlock.showsTime(width: 130))
    }

    // MARK: The month's column

    func testTheMonthsColumnReadsOnThroughTheWeek() {
        let day = Day(year: 2026, month: 12, day: 2)!
        let busy: Set<Day> = [day.adding(days: 1), day.adding(days: 3), day.adding(days: 9)]
        XCTAssertEqual(MacMonthColumn.following(day, has: { busy.contains($0) }), [day.adding(days: 1), day.adding(days: 3)])
    }

    // MARK: Home's board

    func testHomesColumnsEndWhereTheirPanelsEnd() {
        let heights: [CGFloat] = [138, 146, 96, 146, 104]
        let placed = MacMasonry.place(heights, columns: 3, spacing: 16)
        var ends = [CGFloat](repeating: 0, count: 3)
        for i in heights.indices { ends[placed.column[i]] = max(ends[placed.column[i]], placed.y[i] + heights[i]) }
        XCTAssertEqual(ends, [300, 266, 96])
        XCTAssertEqual(placed.height, ends.max())
        XCTAssertEqual(placed.column, [0, 1, 2, 0, 1])
    }

    // MARK: The toolbar's search

    func testTheSearchFoldsBesideTheInspector() {
        XCTAssertEqual(MacSearchWidth.of(.large, inspecting: true), .folded)
        XCTAssertEqual(MacSearchWidth.of(.large), .field(300))
        XCTAssertEqual(MacSearchWidth.of(.medium, inspecting: true), .field(300), "below Large there's no inspector")
    }

    // MARK: The round-three audit

    func testAddAgainUsesTheCoreChoicesInOrder() throws {
        let data = Data(#"""
        {"id":"g","name":"Groceries","groceries":true,"made":true,"to_get":[],
         "ticked":[{"id":"1","text":"Milk","ticked":true}],"chips":["Milk","Bread","Eggs"],
         "suggestions":["Bread","Eggs"]}
        """#.utf8)
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        let list = try decoder.decode(FamilyList.self, from: data)
        XCTAssertEqual(list.chips, ["Milk", "Bread", "Eggs"])
        XCTAssertEqual(list.suggestions, ["Bread", "Eggs"])
    }

    func testAPhotoAtHomeSaysSoBesideItsHouseWhenThereIsAPicture() {
        XCTAssertTrue(MacPhotoBand.shows(hasPicture: true, atHome: true), "a picture here: the house and its words on the band")
        XCTAssertFalse(MacPhotoBand.shows(hasPicture: false, atHome: true), "no picture: its empty state says it once")
        XCTAssertTrue(MacPhotoBand.shows(hasPicture: false, atHome: false), "Catching up")
        XCTAssertFalse(MacPhotoBand.shows(hasPicture: true, atHome: false))
    }

    func testHomesPortraitsAre84OnTheBoardSharingTheRow() {
        XCTAssertEqual(MacHomeBoard.portrait, 84)
        XCTAssertGreaterThanOrEqual(MacHomeBoard.portraitShare.min, MacHomeBoard.portrait)
        XCTAssertEqual(MacHomeBoard.portraitShare.max, 176)
    }

    func testTheDiagnosticsSayWhereThisMacKeepsUpToDateThrough() {
        let text = MacAbout.diagnostics(version: "0.1.0", build: "7", address: "mailbox.example.org", role: "grown_up", familyScreen: false,
                                        devices: 3, lastCaughtUp: "Just now")
        XCTAssertTrue(text.contains("Keeps up to date through: mailbox.example.org"))
        XCTAssertFalse(text.contains("Mailbox"))
    }
}
