import XCTest
@testable import Homefellow

// Round two's layout rules: the wrapping rows that never leave one face alone, the face tray kept
// to one row, the search field's words in a small window, and the preview household's colours.

final class MacRoundTwoLayoutTests: XCTestCase {

    // MARK: Rows that wrap

    func testAGreedyRowTakesWhatFits() {
        let rows = MacFlowLayout.rows(Array(repeating: 56, count: 6), width: 340, spacing: 12, balanced: false)
        XCTAssertEqual(rows.map(\.count), [5, 1])
    }

    func testBalancedRowsNeverLeaveOneAlone() {
        let rows = MacFlowLayout.rows(Array(repeating: 56, count: 6), width: 340, spacing: 12, balanced: true)
        XCTAssertEqual(rows.map(\.count), [3, 3])
        XCTAssertEqual(rows.flatMap { $0 }, Array(0..<6))
    }

    func testBalancedRowsThatFitStayOneRow() {
        let rows = MacFlowLayout.rows(Array(repeating: 56, count: 4), width: 400, spacing: 12, balanced: true)
        XCTAssertEqual(rows.map(\.count), [4])
    }

    func testBalancedRowsKeepTheGreedyCountWhenEvenWontFit() {
        // Uneven widths: an even split would need a third row, so the greedy rows stand.
        let rows = MacFlowLayout.rows([200, 200, 20, 20, 200], width: 420, spacing: 0, balanced: true)
        XCTAssertEqual(rows.count, MacFlowLayout.rows([200, 200, 20, 20, 200], width: 420, spacing: 0, balanced: false).count)
    }

    // MARK: The face tray

    func testTheFaceTrayKeepsToOneRow() {
        let width: CGFloat = 470
        let n = MacFaceTray.facesInOneRow(width: width, of: 12)
        let used = CGFloat(3 + n) * MacFaceTray.captionWidth + CGFloat(n + 2) * MacSpace.s
        XCTAssertLessThanOrEqual(used, width)
        XCTAssertGreaterThan(used + MacFaceTray.captionWidth + MacSpace.s, width)
    }

    func testTheFaceTrayShowsEveryFaceBeforeItsMeasured() {
        XCTAssertEqual(MacFaceTray.facesInOneRow(width: 0, of: 7), 7)
        XCTAssertEqual(MacFaceTray.facesInOneRow(width: 100, of: 7), 1)
    }

    // MARK: Home's board

    func testExpandingHomeSystemsKeepsTheOtherColumnsInPlace() {
        let closed = MacMasonry.place([120, 150, 100, 150, 100], columns: 3, spacing: 16)
        let expanded = MacMasonry.place([120, 400, 100, 150, 100], columns: 3, spacing: 16)
        XCTAssertEqual(closed.column, [0, 1, 2, 0, 1])
        XCTAssertEqual(expanded.column, closed.column)
        XCTAssertEqual(closed.y[3], expanded.y[3])
        XCTAssertEqual(expanded.y[4], 416)
        XCTAssertEqual(expanded.height, 516)
    }

    func testOneColumnStacksInOrder() {
        let placed = MacMasonry.place([10, 20, 30], columns: 1, spacing: 8)
        XCTAssertEqual(placed.column, [0, 0, 0])
        XCTAssertEqual(placed.y, [0, 18, 46])
        XCTAssertEqual(placed.height, 76)
    }

    // MARK: The inspector from the start

    @MainActor
    func testTheInspectorOpensOnWhatNeedsYouWhenNothingIsOnToday() {
        let today = Day("2026-12-02")!
        let todo = DueTodo(id: "t1", title: "Buy stamps", who: nil, due: nil, target: false, weekOf: nil, showsFrom: nil, showing: true,
                           overdue: false, done: false, repeats: false, lastDone: nil, open: true, stopped: nil, about: [])
        XCTAssertEqual(MacInspectorMemory.next([], todos: [todo], today: today), .todo("t1"))
        XCTAssertNil(MacInspectorMemory.next([], todos: [], today: today))
    }

    // MARK: The search field

    func testTheSearchSaysTheHouseholdsNameAtEveryWidth() {
        // The window's least width holds the household's prompt whole: there is no shorter one.
        XCTAssertEqual(MacSearchPrompt.words("The Riveras", tier: .medium), HomeSearch.prompt("The Riveras"))
        XCTAssertEqual(MacSearchPrompt.words("The Riveras", tier: .large), HomeSearch.prompt("The Riveras"))
    }

    // MARK: The preview household

    func testThePreviewColoursEveryoneTheAgendaNames() {
        let reply: [String: Any] = ["agenda": ["items": [["for_whom": [["entity": "e1", "name": "Eli"], ["entity": "x", "name": "Nobody"]]]]]]
        let coloured = MacPreviewSeed.coloured(reply, ["e1": "orange"]) as? [String: Any]
        let whom = ((coloured?["agenda"] as? [String: Any])?["items"] as? [[String: Any]])?.first?["for_whom"] as? [[String: Any]]
        XCTAssertEqual(whom?.first?["colour"] as? String, "orange")
        XCTAssertNil(whom?.last?["colour"] as? String)
    }
}
