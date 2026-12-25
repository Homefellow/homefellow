import XCTest
import SwiftUI
@testable import Homefellow

// Polish round five: the audit's rules and the motion fixes' logic, as
// small pure functions.

final class RoundFiveTests: XCTestCase {

    // MARK: A day's opening hour (docs/app.md 9)

    func testADayOpensOnItsFirstEvent() {
        XCTAssertEqual(DayOpening.startHour(spans: [(9 * 60, 10 * 60), (14 * 60, 15 * 60)], nowMinutes: nil), 9)
        XCTAssertEqual(DayOpening.startHour(spans: [], nowMinutes: nil), Timeline.firstHour, "an empty day at the grid's top")
    }

    func testTodayKeepsTheMorningInSightWithNow() {
        // The 9 am Dentist seen at 3:50 pm: 9 to 4 is seven hours, which eight in sight hold.
        XCTAssertEqual(DayOpening.startHour(spans: [(9 * 60, 10 * 60)], nowMinutes: 15 * 60 + 50, inSight: 8), 9)
        // Too far apart to show both: an hour before now.
        XCTAssertEqual(DayOpening.startHour(spans: [(7 * 60, 8 * 60)], nowMinutes: 18 * 60 + 10, inSight: 8), 17)
        // Nothing on yet: an hour before now.
        XCTAssertEqual(DayOpening.startHour(spans: [], nowMinutes: 11 * 60, inSight: 8), 10)
    }

    func testTodayTakesInWholeAnEventStillOn() {
        // A 3:30 to 5:10 pm block at 6:30 pm on a short screen: from 5 pm it would peek in as a sliver, so from 3 pm.
        XCTAssertEqual(DayOpening.startHour(spans: [(15 * 60 + 30, 17 * 60 + 10)], nowMinutes: 18 * 60 + 30, inSight: 2), 15)
    }

    func testHoursInSight() {
        XCTAssertEqual(DayOpening.inSight(0, hourHeight: 56), 8, "before it's measured")
        XCTAssertEqual(DayOpening.inSight(560, hourHeight: 56), 10)
        XCTAssertEqual(DayOpening.inSight(20, hourHeight: 56), 1)
    }

    // MARK: The preview household answers each command once (iphone-004, ipad-004)

    func testAPreviewQuestionIsAskedOnce() async throws {
        let runner = PreviewRunner()
        func run(_ fields: [String: Any]) async throws -> [String: Any] {
            let data = await runner.run(try JSONSerialization.data(withJSONObject: fields))
            return try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
        }
        let asked = try await run(["do": "ask", "question": "When is Biscuit's next grooming?"])
        let chat = try XCTUnwrap(asked["chat"] as? String)
        let read = try await run(["do": "ask_chat", "chat": chat])
        XCTAssertEqual((read["lines"] as? [Any])?.count, 1, "one bubble for one question")
    }

    // MARK: A to-do just added stays in sight (iphone-003, ipad-007)

    private func due(_ id: String) -> DueTodo {
        DueTodo(id: id, title: id, who: nil, due: Day(year: 2026, month: 11, day: 24), target: false, weekOf: nil, showsFrom: nil,
                showing: true, overdue: false, done: false, repeats: false, lastDone: nil, open: true, stopped: nil, about: [])
    }

    func testAJustAddedToDoTakesTheLastRow() {
        let list = (1...6).map { due("t\($0)") }
        XCTAssertEqual(NeedsYou.pick(list, keeping: "t6").rows.map(\.id), ["t1", "t2", "t3", "t4", "t6"])
        XCTAssertEqual(NeedsYou.pick(list, keeping: "t6").more, 1, "the one it displaced is in \"1 more\"")
        XCTAssertEqual(NeedsYou.pick(list, keeping: "t2").rows.map(\.id), ["t1", "t2", "t3", "t4", "t5"], "already shown: as it was")
        XCTAssertEqual(NeedsYou.pick(list, keeping: nil).rows.map(\.id), ["t1", "t2", "t3", "t4", "t5"])
    }

    // MARK: Reduce Motion (iphone-018)

    func testADoneRowHoldsLessWithReduceMotion() {
        XCTAssertEqual(DoneTiming.beforeClose(reduceMotion: false), 0.45 + Motion.doneHold, accuracy: 0.001)
        XCTAssertEqual(DoneTiming.beforeClose(reduceMotion: true), 0.2 + Motion.doneHold, accuracy: 0.001)
    }

    func testAListsReturnAddsWhatsTyped() {
        XCTAssertEqual(ListTyping.withoutReturns("Eggs\n"), "Eggs")
        XCTAssertEqual(ListTyping.withoutReturns("Eggs\nMilk"), "Eggs Milk")
    }
}
