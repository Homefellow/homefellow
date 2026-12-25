import XCTest
@testable import Homefellow

/// The shared ways of saying times and dates.
final class WordingTests: XCTestCase {
    private func item(_ starts: String, _ ends: String, allDay: Bool = false) -> AgendaItem {
        AgendaItem(event: "e", occurrence: nil, startsAt: Moment(.now), endsAt: Moment(.now), starts: starts, ends: ends, allDay: allDay,
                   title: "t", place: nil, calendar: nil, forWhom: [], note: nil, kind: nil, status: nil, gone: false, madeBy: nil,
                   repeats: false, moved: false, zoneNotKnown: nil)
    }

    func testTimesReadAsTheDesignSaysAndNeverBreak() {
        let nb = Wording.nbsp
        XCTAssertEqual(Wording.time(item("2026-11-24T09:00", "2026-11-24T10:00")), "9\(nb)to\(nb)10\(nb)am")
        XCTAssertEqual(Wording.time(item("2026-11-24T17:00", "2026-11-24T18:00")), "5\(nb)to\(nb)6\(nb)pm")
        XCTAssertEqual(Wording.time(item("2026-11-24T11:00", "2026-11-24T12:30")), "11\(nb)am\(nb)to\(nb)12:30\(nb)pm")
        XCTAssertEqual(Wording.time(item("2026-11-24", "2026-11-25", allDay: true)), "All\(nb)day")
        XCTAssertFalse(Wording.time(item("2026-11-24T09:00", "2026-11-24T10:00")).contains(" "))
    }

    func testDayHeadings() {
        let today = Day("2026-11-24")!
        XCTAssertEqual(Wording.dayHeading(today, today: today), "Today")
        XCTAssertEqual(Wording.dayHeading(today.adding(days: 1), today: today), "Tomorrow")
    }

    func testATodosLine() {
        let today = Day("2026-11-24")!
        let t = DueTodo(id: "t", title: "x", who: nil, due: today, target: false, weekOf: nil, showsFrom: nil, showing: true, overdue: false,
                        done: false, repeats: false, lastDone: nil, open: true, stopped: nil, about: [])
        XCTAssertEqual(Wording.todoLine(t, today: today), "Due today")
        let late = DueTodo(id: "l", title: "x", who: nil, due: Day("2026-11-22")!, target: false, weekOf: nil, showsFrom: nil, showing: true,
                           overdue: true, done: false, repeats: false, lastDone: nil, open: true, stopped: nil, about: [])
        XCTAssertEqual(Wording.todoLine(late, today: today), "Was due Sunday", "a passed day, calmly: never \"Since\" or \"overdue\"")
    }

    func testTheFamilyScreensLateRepeatingTodoLeadsWithWasDue() {
        let today = Day("2026-11-24")!
        func todo(due: Day, overdue: Bool) -> DueTodo {
            DueTodo(id: "g", title: "Take Biscuit to the groomer", who: nil, due: due, target: false, weekOf: nil, showsFrom: nil,
                    showing: true, overdue: overdue, done: false, repeats: true, lastDone: nil, repeatsEvery: Length(8, .weeks),
                    open: true, stopped: nil, about: [])
        }
        XCTAssertEqual(ScreenReading.line(todo(due: Day("2026-11-22")!, overdue: true), today: today), "Was due Sunday")
        XCTAssertEqual(ScreenReading.line(todo(due: Day("2026-12-01")!, overdue: false), today: today), "Every 8 weeks")
    }

    func testKeepLastWords() {
        XCTAssertEqual(Wording.keepLastWords("will need the new ones."), "will need the new\u{00A0}ones.")
        XCTAssertEqual(Wording.keepLastWords("One"), "One")
    }
}
