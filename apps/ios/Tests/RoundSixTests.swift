import XCTest
@testable import Homefellow

@MainActor
final class RoundSixTests: XCTestCase {

    func testAnInspectorNarrowsTodayToASingleStack() {
        let cards = ResolvedTodayBoard.fallback().activeWidgets
        let upright = BentoPlan(cards, width: 786, height: 960)
        XCTAssertFalse(upright.stack)
        XCTAssertEqual(upright.rows.map { $0.map(\.id) }, [["schedule"], ["todos", "groceries"]])
        let narrowed = BentoPlan(cards, width: 786 - WideShell.inspectorWidth, height: 960)
        XCTAssertTrue(narrowed.stack)
        XCTAssertEqual(narrowed.rows.flatMap { $0 }, cards)
    }
}
