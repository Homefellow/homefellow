import SwiftUI
import XCTest
@testable import Homefellow

/// Round six: the clock over a painting, and an upright inspector moving the board once.
@MainActor
final class RoundSixTests: XCTestCase {
    func testTheClockIsLightOverAPaintingInEitherLook() {
        // Over the painting the bar is dark, so the status bar's clock is light, in light and dark (iphone-r4n001).
        XCTAssertEqual(PaintingSoftening.barScheme(over: true, wide: false, colorScheme: .light), .dark)
        XCTAssertEqual(PaintingSoftening.barScheme(over: true, wide: false, colorScheme: .dark), .dark)
        // Once the painting has gone, the screen's own.
        XCTAssertEqual(PaintingSoftening.barScheme(over: false, wide: false, colorScheme: .light), .light)
        XCTAssertEqual(PaintingSoftening.barScheme(over: false, wide: false, colorScheme: .dark), .dark)
        // Beside the iPad's light sidebar, the screen's own.
        XCTAssertEqual(PaintingSoftening.barScheme(over: true, wide: true, colorScheme: .light), .light)
    }

    func testABoardsPaintingIsGoneByTheToolbarsPoint() {
        // The bar takes its ground at `awayAfter`: the painting has wholly dissolved by then, and starts a ramp before.
        XCTAssertEqual(PaintingAway.board(scrolled: PaintingSoftening.awayAfter), 1)
        XCTAssertEqual(PaintingAway.board(scrolled: PaintingSoftening.awayAfter - PaintingAway.ramp), 0)
        XCTAssertEqual(PaintingAway.board(scrolled: PaintingSoftening.awayAfter - PaintingAway.ramp / 2), 0.5)
        XCTAssertEqual(PaintingAway.board(scrolled: 0), 0)
    }

    func testAnUprightInspectorTakesItsWidth() {
        XCTAssertEqual(WideShell.uprightRoom(open: true), WideShell.inspectorWidth)
        XCTAssertEqual(WideShell.uprightRoom(open: false), 0)
    }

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
