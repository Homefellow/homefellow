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

    func testChipsNeverLeaveOneAlone() {
        // Four chips where three fit: two and two, not three and one.
        XCTAssertEqual(FlowLayout.rows([80, 66, 74, 70], width: 300, spacing: 8), [0..<2, 2..<4])
        // All on one line when they fit.
        XCTAssertEqual(FlowLayout.rows([80, 66, 74], width: 300, spacing: 8), [0..<3])
        // Two and one stays (the row before has only two to give).
        XCTAssertEqual(FlowLayout.rows([140, 140, 140], width: 300, spacing: 8), [0..<2, 2..<3])
    }

}
