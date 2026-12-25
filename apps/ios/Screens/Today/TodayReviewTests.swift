import Foundation
import XCTest
@testable import Homefellow

// The independent review's expectations for awkward days and times, adopted. Two are changed to the coordinator's
// decision on Week: a film from 11:30 pm to 12:30 am is listed on Friday too, saying "Until 12:30 am", at the top
// of Friday's page (not as an all-day line).

private func day(_ s: String) -> Day { Day(s)! }
private let chicago = TimeZone(identifier: "America/Chicago")!
private let family = AgendaCalendar(id: "ca1", name: "Family", colour: "#3F8A4E", whose: nil, busyOnly: false)

private func item(_ starts: String, _ ends: String, allDay: Bool = false, title: String? = "Thing", id: String = UUID().uuidString,
                  zone: TimeZone = chicago) -> AgendaItem {
    func moment(_ s: String) -> Moment {
        if let w = WallTime(s) { return Moment(w.date(in: zone)) }
        return Moment((Day(s) ?? Day("2026-11-23")!).start(in: zone))
    }
    return AgendaItem(event: id, occurrence: nil, startsAt: moment(starts), endsAt: moment(ends), starts: starts, ends: ends, allDay: allDay,
                      title: title, place: nil, calendar: family, forWhom: [], note: nil, kind: nil, status: nil, gone: false,
                      madeBy: nil, repeats: false, moved: false, zoneNotKnown: nil)
}

private func span(_ i: AgendaItem) -> String { AgendaPlacing.days(i).map { "\($0.lowerBound)...\($0.upperBound)" } ?? "nil" }

final class TodayReviewTests: XCTestCase {

    // 1. 11:30 pm to 12:30 am.
    func testLateFilm() {
        let film = item("2026-11-26T23:30", "2026-11-27T00:30")
        XCTAssertEqual(TodayWords.time(film), "11:30 pm to 12:30 am")
        XCTAssertEqual(TodayWords.when(film), "Thursday, November 26, 11:30 pm to 12:30 am")
        XCTAssertEqual(TodayWords.column(film), "11:30\u{00A0}pm to 12:30\u{00A0}am", "the same form as every other time")
        XCTAssertEqual(span(film), "2026-11-26...2026-11-27")
        let placed = AgendaPlacing.byDay([film], from: day("2026-11-23"))
        XCTAssertEqual(placed.map(\.day), [day("2026-11-26")], "the agenda has it once, on Thursday")
        // What Friday's views get: is a half hour past midnight shown as something on Friday, and how?
        XCTAssertEqual(AgendaPlacing.on(day("2026-11-27"), [film]).count, 1, "Friday lists it, saying so plainly")
        XCTAssertEqual(TodayWords.weekLine(film, on: day("2026-11-27")), "Until 12:30 am", "Week says until when, never All day")
        XCTAssertEqual(TodayWords.weekLine(film, on: day("2026-11-26")), "11:30 pm", "and its start on Thursday")
        XCTAssertEqual(TodayWords.until(film, on: day("2026-11-27")), "Until 12:30 am", "Friday's page says until when")
        XCTAssertEqual(AgendaPlacing.minutes(film, on: day("2026-11-26")).map { "\($0.start)-\($0.end)" }, "1410-1440")
        XCTAssertNil(AgendaPlacing.minutes(film, on: day("2026-11-27")))
    }

    // 2. All day on the last day of a month.
    func testLastDayOfMonth() {
        let e = item("2026-11-30", "2026-12-01", allDay: true)
        XCTAssertEqual(span(e), "2026-11-30...2026-11-30")
        XCTAssertEqual(TodayWords.when(e), "Monday, November 30, all day")
        XCTAssertEqual(AgendaPlacing.on(day("2026-12-01"), [e]).count, 0)
        XCTAssertEqual(AgendaPlacing.on(day("2026-11-30"), [e]).count, 1)
        XCTAssertNil(TodayWords.until(e, on: day("2026-11-30")))
        let nye = item("2026-12-31", "2027-01-01", allDay: true)
        XCTAssertEqual(span(nye), "2026-12-31...2026-12-31")
        let late = item("2026-12-31T22:00", "2027-01-01T01:00")
        XCTAssertEqual(TodayWords.time(late), "10 pm to 1 am")
        XCTAssertEqual(TodayWords.until(late, on: day("2027-01-01")), "Until 1 am")
    }

    // 3. A three-day trip.
    func testTrip() {
        let trip = item("2026-11-27", "2026-11-30", allDay: true)
        XCTAssertEqual(span(trip), "2026-11-27...2026-11-29")
        XCTAssertEqual(TodayWords.when(trip), "Friday, November 27 to Sunday, November 29")
        XCTAssertEqual(TodayWords.until(trip, on: day("2026-11-27")), "Until Sunday, November 29")
        XCTAssertEqual(AgendaPlacing.byDay([trip], from: day("2026-11-23")).map(\.day), [day("2026-11-27")])
        XCTAssertEqual(AgendaPlacing.byDay([trip], from: day("2026-11-28")).map(\.day), [day("2026-11-28")], "began before today: under today")
        XCTAssertEqual(AgendaPlacing.byDay([trip], from: day("2026-11-30")).count, 0)
        for d in ["2026-11-27", "2026-11-28", "2026-11-29"] { XCTAssertEqual(AgendaPlacing.on(day(d), [trip]).count, 1, d) }
        XCTAssertEqual(AgendaPlacing.on(day("2026-11-30"), [trip]).count, 0)
        XCTAssertEqual(AgendaPlacing.on(day("2026-11-26"), [trip]).count, 0)
        let over = item("2026-11-29", "2026-12-03", allDay: true)
        XCTAssertEqual(span(over), "2026-11-29...2026-12-02")
        XCTAssertEqual(TodayWords.when(over), "Sunday, November 29 to Wednesday, December 2")
        // Timed, over a weekend.
        let cabin = item("2026-11-27T18:00", "2026-11-29T00:00")
        XCTAssertEqual(span(cabin), "2026-11-27...2026-11-28", "ending at midnight Sunday is ending Saturday")
        // Exactly 24 hours.
        let whole = item("2026-11-27T18:00", "2026-11-28T18:00")
        XCTAssertEqual(TodayWords.time(whole), "From 6 pm", "a 24-hour event doesn't read '6 pm to 6 pm'")
        XCTAssertEqual(TodayWords.when(whole), "Friday, November 27, 6 pm to Saturday, November 28, 6 pm", "the sheet names both days")
    }

    // 4. Malformed things must not crash.
    func testMalformed() {
        let zero = item("2026-11-27", "2026-11-27", allDay: true)
        XCTAssertEqual(span(zero), "2026-11-27...2026-11-27")
        let backwards = item("2026-11-27T10:00", "2026-11-26T09:00")
        XCTAssertEqual(span(backwards), "2026-11-27...2026-11-27")
        XCTAssertEqual(TodayWords.time(backwards), "10:00 am")
        let odd = item("2026-11-27T10:00", "2026-11-28", allDay: false)
        _ = TodayWords.time(odd); _ = TodayWords.when(odd); _ = AgendaPlacing.days(odd); _ = TodayWords.until(odd, on: day("2026-11-27"))
        let unreadable = item("soon", "later")
        XCTAssertEqual(span(unreadable), "nil")
        XCTAssertEqual(AgendaPlacing.byDay([unreadable], from: day("2026-11-23")).count, 0)
        _ = AgendaPlacing.columns([("a", 600, 600), ("b", 600, 590), ("c", 0, 1440)])
    }

    // 5. The two clock-change days in Chicago (March 8 and November 1, 2026).
    func testClockChanges() {
        let spring = day("2026-03-08"), fall = day("2026-11-01")
        XCTAssertEqual(spring.adding(days: 1), day("2026-03-09"))
        XCTAssertEqual(spring.adding(days: -1), day("2026-03-07"))
        XCTAssertEqual(fall.adding(days: 1), day("2026-11-02"))
        XCTAssertEqual(Set(TodayDays.week(of: spring, weekStarts: "sunday")).count, 7)
        XCTAssertEqual(TodayDays.week(of: spring, weekStarts: "sunday").first, spring)
        XCTAssertEqual(TodayDays.week(of: fall, weekStarts: "monday").first, day("2026-10-26"))
        XCTAssertEqual(TodayDays.week(of: fall, weekStarts: "monday").last, fall)
        let early = item("2026-03-08T01:30", "2026-03-08T03:30")
        XCTAssertEqual(TodayWords.time(early), "1:30 to 3:30 am")
        XCTAssertEqual(span(early), "2026-03-08...2026-03-08")
        let night = item("2026-10-31T23:00", "2026-11-01T01:30")
        XCTAssertEqual(TodayWords.time(night), "11 pm to 1:30 am")
        XCTAssertEqual(AgendaPlacing.byDay([night], from: day("2026-10-25")).map(\.day), [day("2026-10-31")])
        // The date pickers: a day handed to a picker as noon and read back must be the same day, in any zone,
        // every day of three years (zones whose clocks change at midnight, far-east and far-west ones).
        for name in ["America/Chicago", "America/Santiago", "Africa/Cairo", "America/Havana", "Asia/Beirut", "Pacific/Apia", "Asia/Kolkata",
                     "Australia/Lord_Howe", "Pacific/Kiritimati", "Pacific/Pago_Pago", "America/Sao_Paulo", "Asia/Tehran"] {
            let zone = TimeZone(identifier: name)!
            var d = day("2026-01-01")
            var bad: [String] = []
            for _ in 0..<1096 {
                if Day(TodayDays.noon(d, in: zone), in: zone) != d { bad.append("\(d)") }
                d = d.adding(days: 1)
            }
            XCTAssertEqual(bad, [], "noon round trip in \(name)")
        }
    }

    // 6. A week starting Sunday and Monday.
    func testWeekStarts() {
        XCTAssertEqual(TodayDays.weekStart(of: day("2026-11-22"), weekStarts: "sunday"), day("2026-11-22"))
        XCTAssertEqual(TodayDays.weekStart(of: day("2026-11-22"), weekStarts: "monday"), day("2026-11-16"))
        XCTAssertEqual(TodayDays.weekStart(of: day("2026-11-23"), weekStarts: "monday"), day("2026-11-23"))
        XCTAssertEqual(TodayDays.weekStart(of: day("2026-11-28"), weekStarts: "sunday"), day("2026-11-22"))
        XCTAssertEqual(TodayDays.weekStart(of: day("2027-01-01"), weekStarts: "monday"), day("2026-12-28"))
        XCTAssertEqual(TodayDays.week(of: day("2026-11-25"), weekStarts: "sunday").map(TodayWords.stripLetter), ["S", "M", "T", "W", "T", "F", "S"])
        XCTAssertEqual(TodayDays.week(of: day("2026-11-25"), weekStarts: "monday").map(TodayWords.stripLetter), ["M", "T", "W", "T", "F", "S", "S"])
        XCTAssertEqual(TodayWords.shortDay(day("2026-11-24")), "Tue 24")
    }

    // 7. February, leap and not; month grids.
    func testFebruary() {
        XCTAssertEqual(TodayDays.daysIn(year: 2028, month: 2), 29)
        XCTAssertEqual(TodayDays.daysIn(year: 2026, month: 2), 28)
        XCTAssertEqual(TodayDays.daysIn(year: 2100, month: 2), 28)
        let leapSun = TodayDays.monthGrid(year: 2028, month: 2, weekStarts: "sunday")
        XCTAssertEqual(leapSun.count, 5)
        XCTAssertEqual(leapSun[0].map { $0?.day }, [nil, nil, 1, 2, 3, 4, 5])
        XCTAssertEqual(leapSun[4].map { $0?.day }, [27, 28, 29, nil, nil, nil, nil])
        let leapMon = TodayDays.monthGrid(year: 2028, month: 2, weekStarts: "monday")
        XCTAssertEqual(leapMon[0].map { $0?.day }, [nil, 1, 2, 3, 4, 5, 6])
        XCTAssertEqual(leapMon.last!.map { $0?.day }, [28, 29, nil, nil, nil, nil, nil])
        let plain = TodayDays.monthGrid(year: 2026, month: 2, weekStarts: "sunday")
        XCTAssertEqual(plain.count, 4, "February 2026 starts on a Sunday: exactly four weeks")
        XCTAssertEqual(TodayDays.monthGrid(year: 2026, month: 2, weekStarts: "monday").count, 5)
        for (y, m) in [(2026, 11), (2026, 12), (2027, 1), (2028, 2), (2026, 5), (2026, 8)] {
            for ws in ["sunday", "monday"] {
                let g = TodayDays.monthGrid(year: y, month: m, weekStarts: ws)
                let days = g.flatMap { $0 }.compactMap { $0 }
                XCTAssertEqual(days.count, TodayDays.daysIn(year: y, month: m))
                XCTAssertEqual(days, days.sorted())
                XCTAssertTrue(g.allSatisfy { $0.count == 7 })
                for row in g { for (i, d) in row.enumerated() { if let d { XCTAssertEqual((d.weekday - TodayDays.firstWeekday(ws) + 7) % 7, i, "\(d) in the wrong column") } } }
            }
        }
        XCTAssertTrue(TodayDays.month(2026, 12, adding: 1) == (2027, 1))
        XCTAssertTrue(TodayDays.month(2026, 1, adding: -1) == (2025, 12))
        XCTAssertTrue(TodayDays.month(2026, 11, adding: -13) == (2025, 10))
        XCTAssertEqual(TodayWords.monthTitle(year: 2028, month: 2), "February 2028")
    }

    // 8. A to-do row's words at edges.
    func testTodoEdges() {
        XCTAssertEqual(TodoWords.before(0), "The same day as")
        XCTAssertEqual(TodoWords.before(14), "2 weeks before")
        XCTAssertEqual(TodoWords.before(3), "3 days before")
        XCTAssertEqual(TodoWords.every(Length(1, .years)!), "Every year")
        XCTAssertEqual(TodoWords.every(Length(3, .months)!), "Every 3 months")
    }

    // 9. How long the placing takes for a busy year, as Today's body does it on each pass: once for the agenda, seven
    // times for the strip's dots; Month does it for each day of the grid, twice.
    func testHowLongABusyYearTakes() {
        var items: [AgendaItem] = []
        var d = day("2026-10-23")
        for n in 0..<396 {
            for h in [7, 9, 15, 17] { items.append(item("\(d)T" + String(format: "%02d:00", h), "\(d)T" + String(format: "%02d:45", h), id: "r\(h)-\(n)")) }
            if n % 3 == 0 { items.append(item("\(d)", "\(d.adding(days: 1))", allDay: true, id: "a\(n)")) }
            d = d.adding(days: 1)
        }
        let today = day("2026-11-23")
        func time(_ what: String, _ work: () -> Void) {
            let t = Date()
            for _ in 0..<5 { work() }
            print("PERF \(what): \(String(format: "%.1f", Date().timeIntervalSince(t) / 5 * 1000)) ms for \(items.count) items")
        }
        time("agenda byDay (once per body pass)") { _ = AgendaPlacing.byDay(items, from: today) }
        time("week strip dots (7 x on)") { for i in 0..<7 { _ = AgendaPlacing.on(today.adding(days: i), items) } }
        time("month dots (30 days x 2 x on)") { for i in 0..<30 { _ = AgendaPlacing.on(today.adding(days: i), items); _ = AgendaPlacing.on(today.adding(days: i), items) } }
    }

    // 10. Finding 6, before and after: what Today did on every scroll frame (place the year, then the strip's seven
    // days) against what it does now (the year indexed once per read; each frame looks days up, and Today's body
    // isn't run by scrolling at all).
    func testTodayPerFrameBeforeAndAfter() {
        var items: [AgendaItem] = []
        var d = day("2026-10-23")
        for n in 0..<396 {
            for h in [7, 9, 15, 17] { items.append(item("\(d)T" + String(format: "%02d:00", h), "\(d)T" + String(format: "%02d:45", h), id: "r\(h)-\(n)")) }
            if n % 3 == 0 { items.append(item("\(d)", "\(d.adding(days: 1))", allDay: true, id: "a\(n)")) }
            d = d.adding(days: 1)
        }
        let today = day("2026-11-23")
        func ms(_ work: () -> Void) -> Double {
            let t = Date()
            for _ in 0..<5 { work() }
            return Date().timeIntervalSince(t) / 5 * 1000
        }
        let before = ms { _ = AgendaPlacing.byDay(items, from: today); for i in 0..<7 { _ = AgendaPlacing.on(today.adding(days: i), items) } }
        let monthBefore = ms { for i in 0..<30 { _ = AgendaPlacing.on(today.adding(days: i), items); _ = AgendaPlacing.on(today.adding(days: i), items) } }
        var index: [Day: [AgendaItem]] = [:]
        let once = ms { index = AgendaPlacing.index(items); _ = TodayModel.agendaDays(items, todos: [:], today: today) }
        let after = ms { for i in 0..<7 { _ = index[today.adding(days: i)] } }
        let monthAfter = ms { for i in 0..<30 { _ = index[today.adding(days: i)]; _ = index[today.adding(days: i)] } }
        print("PERF per body pass, Agenda: before \(String(format: "%.1f", before)) ms, after \(String(format: "%.3f", after)) ms (\(items.count) items)")
        print("PERF per body pass, Month: before \(String(format: "%.1f", monthBefore)) ms, after \(String(format: "%.3f", monthAfter)) ms")
        print("PERF once per read now: \(String(format: "%.1f", once)) ms")
        XCTAssertEqual(index[today]?.count, AgendaPlacing.on(today, items).count, "the index holds what placing gives")
        XCTAssertEqual(index[today]?.map(\.event), AgendaPlacing.on(today, items).map(\.event), "in the same order")
    }

    // The smaller fixes.
    func testSmallerFixes() {
        XCTAssertEqual(TodayWords.ownDayName(day("2026-11-22"), today: day("2026-11-23")), "Sunday", "Add to Sunday on a day's own page")
        XCTAssertEqual(TodayWords.ownDayName(day("2026-12-20"), today: day("2026-11-23")), "Sunday", "weeks away, still its weekday")
        let trip = item("2026-11-27T18:00", "2026-11-29T14:00")
        XCTAssertEqual(TodayWords.weekLine(trip, on: day("2026-11-27")), "6 pm", "a trip's first day shows its start")
        XCTAssertEqual(TodayWords.weekLine(trip, on: day("2026-11-28")), "All day", "a whole day in the middle")
        XCTAssertEqual(TodayWords.weekLine(trip, on: day("2026-11-29")), "Until 2 pm", "its last day")
        let soccer1 = item("2026-11-23T17:00", "2026-11-23T18:00", id: "s"), books = item("2026-11-24", "2026-11-25", allDay: true, id: "b")
        let days = TodayModel.agendaDays([soccer1, books], todos: [day("2026-11-24"): [DueTodo(id: "t", title: "Pack", who: nil, due: day("2026-11-24"), target: false, weekOf: nil, showsFrom: nil, showing: true, overdue: false, done: false, repeats: false, lastDone: nil, open: true, stopped: nil, about: [])]], today: day("2026-11-23"))
        XCTAssertEqual(days.map(\.day), [day("2026-11-23"), day("2026-11-24")])
        XCTAssertEqual(days[1].todos.map(\.id), ["t"], "a to-do on its day")
        let current = TodayModel.agendaDays([], todos: [day("2026-11-23"): [DueTodo(id: "t", title: "Pack", who: nil, due: day("2026-11-23"), target: false, weekOf: nil, showsFrom: nil, showing: true, overdue: false, done: false, repeats: false, lastDone: nil, open: true, stopped: nil, about: [])]], today: day("2026-11-23"))
        XCTAssertEqual(current.first?.todos.map(\.id), ["t"], "a task due today also belongs on Calendar")
    }
}
