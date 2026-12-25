import XCTest
import SwiftUI
@testable import Homefellow

// The layout rules added in the polish pass: small pure functions that decide
// where and how much of something shows.

final class PolishLayoutTests: XCTestCase {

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

    func testListsPreview() {
        XCTAssertEqual(ListsPreview.lines(["Dog food", "Bananas", "Whipped cream", "Milk", "Pie crust"]),
                       ["Dog food, Bananas, Whipped cream, Milk", "Dog food, Bananas, Whipped cream", "Dog food, Bananas", "Dog food"],
                       "the first four, then fewer, each ending at a whole thing")
        XCTAssertEqual(ListsPreview.lines(["Sunscreen"]), ["Sunscreen"])
        XCTAssertEqual(ListsPreview.lines([]), [])
    }

    func testWeekRowsShareTheScreen() {
        XCTAssertEqual(WeekFill.rowHeight(room: 0), 52, "nothing measured yet")
        XCTAssertEqual(WeekFill.rowHeight(room: 300), 52, "a short screen keeps the least")
        XCTAssertEqual(WeekFill.rowHeight(room: 560), 80, "a seventh of the room")
        XCTAssertEqual(WeekFill.rowHeight(room: 1200), 104, "never taller than the most")
    }

    func testTodoSheetFitsWhatItHolds() {
        XCTAssertNil(TodoSheetFit.fitted(content: 0), "not read yet: no fitted height")
        XCTAssertEqual(TodoSheetFit.detents(content: 0), [.medium, .large])
        XCTAssertEqual(TodoSheetFit.fitted(content: 500), .height(572), "its content and its bar")
        XCTAssertEqual(TodoSheetFit.detents(content: 500), [.height(572), .large], "and full height above")
    }

    func testOnlyAnEnabledDestructiveButtonTakesTheErrorRed() {
        XCTAssertTrue(PlainWordsStyle.errorInk(role: .destructive, enabled: true))
        XCTAssertFalse(PlainWordsStyle.errorInk(role: .destructive, enabled: false))
        XCTAssertFalse(PlainWordsStyle.errorInk(role: nil, enabled: true))
        XCTAssertFalse(PlainWordsStyle.errorInk(role: .cancel, enabled: true))
    }
}

final class HomeTopBandTests: XCTestCase {
    /// The sheet under Home's painting holds the portrait row with 16 pt above the rings and 12 under the names.
    func testBandHoldsTheRow() {
        let row: CGFloat = 96
        let sheet = HomeTopBand.below(row: row) + Space.sheetCorner
        XCTAssertEqual(sheet, row + 16 + 12)
        XCTAssertEqual(HomeTopBand.below(row: 0), 2, "never less than the corners' overlap allows")
    }
}

final class WeekTitleTests: XCTestCase {
    /// A week within one month is headed by the month; one across two months by both ends.
    func testWeekTitle() {
        let within = TodayWords.weekTitle(first: Day("2026-12-06")!, last: Day("2026-12-12")!)
        XCTAssertEqual(within, TodayWords.monthTitle(year: 2026, month: 12))
        let across = TodayWords.weekTitle(first: Day("2026-11-29")!, last: Day("2026-12-05")!)
        XCTAssertTrue(across.contains("29") && across.contains("5") && across.contains("\u{2013}"), across)
        XCTAssertFalse(across.contains("2026"), "same year: no year: \(across)")
        let newYear = TodayWords.weekTitle(first: Day("2026-12-27")!, last: Day("2027-01-02")!)
        XCTAssertTrue(newYear.contains("2026") && newYear.contains("2027"), newYear)
    }
}

final class AgendaGridTests: XCTestCase {
    /// A to-do's title starts where an event's does: rule 3 + 12 + time + 12, the row's 8 pt gap included.
    func testCheckColumnLinesUpTitles() {
        let eventTitle = 3 + Space.s + AgendaGrid.compactTime + Space.s
        XCTAssertEqual(AgendaGrid.checkColumn(time: AgendaGrid.compactTime) + Space.xs, eventTitle)
    }
}

final class ListAddersTests: XCTestCase {
    /// Show a face only for someone else's additions, even when one person added everything.
    func testFacesOnlyForOthers() {
        XCTAssertTrue(ListAdders.shown("sam", me: "jo"))
        XCTAssertFalse(ListAdders.shown("jo", me: "jo"))
        XCTAssertFalse(ListAdders.shown(nil, me: "jo"))
        XCTAssertEqual(ListAdders.others(["jo", "sam", "eli", "mia", "ana"], me: "jo"), ["sam", "eli", "mia"])
    }
}

final class DeviceGlyphTests: XCTestCase {
    private func device(_ name: String?, type: String?, this: Bool = false, hub: Bool = false) -> DeviceInfo {
        DeviceInfo(device: "d", thisDevice: this, name: name, person: nil, adult: true, joinedAt: nil, removedAt: nil, lastEntryAt: nil,
                   node: hub ? true : nil, deviceType: type)
    }

    /// Every device row has a glyph, so the list's words share one edge.
    func testGlyphs() {
        XCTAssertEqual(PhonesWords.glyph(device("Sam's iPhone", type: "phone"), thisModel: "iPad"), "iphone")
        XCTAssertEqual(PhonesWords.glyph(device("Kitchen", type: "tablet"), thisModel: "iPhone"), "ipad")
        XCTAssertEqual(PhonesWords.glyph(device(nil, type: nil, this: true), thisModel: "iPad"), "ipad")
        XCTAssertEqual(PhonesWords.glyph(device("Jo's MacBook", type: nil), thisModel: "iPhone"), "laptopcomputer")
        XCTAssertEqual(PhonesWords.glyph(device("Hub", type: "computer", hub: true), thisModel: "iPhone"), "server.rack")
    }
}

final class BoardGridTests: XCTestCase {
    func testLandscapePinsTheTimelineAndPairsTheFourSmallerCards() {
        let small = ["todos", "chores", "groceries", "photo"].map {
            WidgetPlacement(id: $0, on: true, variant: "list", size: .quarter)
        }
        let timeline = WidgetPlacement(id: "schedule", on: true, variant: "timeline", size: .leftHalf)
        let plan = BentoPlan([timeline] + small, width: 1120, height: 720)
        XCTAssertEqual(plan.leading, timeline)
        XCTAssertEqual(plan.rows.map { $0.map(\.id) }, [["todos", "chores"], ["groceries", "photo"]])
    }

    func testFullWidthScheduleStaysAboveTheOtherCards() {
        let schedule = WidgetPlacement(id: "schedule", on: true, variant: "threeday", size: .topWide)
        let cards = [schedule] + ["chores", "groceries", "todos"].map {
            WidgetPlacement(id: $0, on: true, variant: "list", size: .compact)
        }
        let horizontal = BentoPlan(cards, width: 1120, height: 720)
        XCTAssertNil(horizontal.leading)
        XCTAssertEqual(horizontal.rows.map(\.count), [1, 3])
        let vertical = BentoPlan(cards, width: 770, height: 1030)
        XCTAssertEqual(vertical.rows.map(\.count), [1, 2, 1])
        XCTAssertEqual(vertical.rows.flatMap { $0 }, cards)
    }

    func testFootFadeLeavesRoomForTheLastRow() {
        // Below iOS 26 the fade is wholly the ground from 8 pt above the bar, fading over the 32 pt above that: a
        // screen keeps more scroll room than both, so its last row always rises clear of it.
        XCTAssertGreaterThan(FootFade.fallbackRoom, FootFade.fade + FootFade.solidAbove)
        XCTAssertEqual(FootFade.fallbackRoom, 48)
        // On iOS 26 the system's scroll-edge effect softens the foot: no fade is drawn and no room kept for one.
        XCTAssertEqual(FootFade.room, SystemCan.scrollEdgeEffect ? 0 : 48)
    }

    func testAPageComingRowsWordsShareOneEdge() {
        // The date leaf (44), then one slot (the rule or the check), then the words: 16 + 44 + 12 + 24 + 12.
        XCTAssertEqual(PageComingRow.textInset, 108)
    }

    func testHomeBoardColumns() {
        // An 11-inch iPad sideways beside the sidebar (about 880 pt inside the margins): three across.
        XCTAssertEqual(HomeBoardLayout.columns(contentWidth: 880, tier: .wide), 3)
        // Upright (medium): two across; narrower than two panels' least: one.
        XCTAssertEqual(HomeBoardLayout.columns(contentWidth: 786, tier: .medium), 2)
        XCTAssertEqual(HomeBoardLayout.columns(contentWidth: 500, tier: .medium), 1)
        // Masonry: each panel goes under the column that ends highest (the leading of ties), at its own height.
        let placed = HomeBoardLayout.place([100, 120, 140, 200, 60], columns: 3, spacing: 20)
        XCTAssertEqual(placed.column, [0, 1, 2, 0, 1])
        XCTAssertEqual(placed.y, [0, 0, 0, 120, 140], "each starts where its own column ends, not below a row")
        XCTAssertEqual(placed.height, 320, "the board ends at its longest column's last panel")
        // Two across (medium): a tall first panel leaves its column long, so the next two stack in the other.
        let two = HomeBoardLayout.place([300, 100, 100, 80], columns: 2, spacing: 20)
        XCTAssertEqual(two.column, [0, 1, 1, 1])
        XCTAssertEqual(two.y, [0, 0, 120, 240])
        XCTAssertEqual(two.height, 320)
        // A panel that shows nothing takes no place and adds no gap.
        let empty = HomeBoardLayout.place([100, 0, 50], columns: 2, spacing: 20)
        XCTAssertEqual(empty.y, [0, 0, 0])
        XCTAssertEqual(empty.column, [0, 1, 1])
        XCTAssertEqual(empty.height, 100)
        XCTAssertEqual(HomeBoardLayout.place([], columns: 3, spacing: 20).height, 0)
        // Four panels sideways: two by two, not three across with one alone; five or six stay three across.
        XCTAssertEqual(HomeBoardLayout.columns(contentWidth: 880, tier: .wide, panels: 4), 2)
        XCTAssertEqual(HomeBoardLayout.columns(contentWidth: 880, tier: .wide, panels: 5), 3)
        XCTAssertEqual(HomeBoardLayout.columns(contentWidth: 880, tier: .wide, panels: 6), 3)
        XCTAssertEqual(HomeBoardLayout.columns(contentWidth: 880, tier: .wide, panels: 3), 3)
    }

    func testAPageHasTwoColumnsFrom760() {
        XCTAssertFalse(PageLayout.twoColumns(width: 402, typeSize: .large), "an iPhone: one column")
        XCTAssertTrue(PageLayout.twoColumns(width: 942, typeSize: .large), "an iPad's content beside the sidebar")
        XCTAssertFalse(PageLayout.twoColumns(width: 942, typeSize: .accessibility3), "the largest sizes keep one column")
    }

    func testChipsNeverLeaveOneAlone() {
        // Four chips where three fit: two and two, not three and one.
        XCTAssertEqual(FlowLayout.rows([80, 66, 74, 70], width: 300, spacing: 8), [0..<2, 2..<4])
        // All on one line when they fit.
        XCTAssertEqual(FlowLayout.rows([80, 66, 74], width: 300, spacing: 8), [0..<3])
        // Two and one stays (the row before has only two to give).
        XCTAssertEqual(FlowLayout.rows([140, 140, 140], width: 300, spacing: 8), [0..<2, 2..<3])
    }

}
