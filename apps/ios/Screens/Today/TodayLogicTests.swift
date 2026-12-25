import Foundation
import XCTest
@testable import Homefellow

// Unit tests for TodayLogic.swift: days, times, all-day and overnight events, the week's first day, months, changes
// of clocks, What needs you, the to-do groups and words. Run with `python3 harness/app.py test`.

private func expect<T: Equatable>(_ got: T, _ want: T, _ what: String, file: StaticString = #filePath, line: UInt = #line) {
    XCTAssertEqual(got, want, what, file: file, line: line)
}

private func day(_ s: String) -> Day { Day(s)! }
private func wall(_ s: String) -> WallTime { WallTime(s)! }

private let chicago = TimeZone(identifier: "America/Chicago")!
private let family = AgendaCalendar(id: "ca1", name: "Family", colour: "#3F8A4E", whose: nil, busyOnly: false)
private let work = AgendaCalendar(id: "ca3", name: "Work", colour: "#7A4FB0", whose: Whom(entity: "jo", name: "Jo"), busyOnly: true)

/// An agenda item as the core gives it: wall times in the household's zone, moments in UTC.
private func item(_ starts: String, _ ends: String, allDay: Bool = false, title: String? = "Dentist", calendar: AgendaCalendar? = family,
          id: String = UUID().uuidString, zone: TimeZone = chicago) -> AgendaItem {
    func moment(_ s: String) -> Moment {
        if let w = WallTime(s) { return Moment(w.date(in: zone)) }
        return Moment(Day(s)!.start(in: zone))
    }
    return AgendaItem(event: id, occurrence: nil, startsAt: moment(starts), endsAt: moment(ends), starts: starts, ends: ends, allDay: allDay,
                      title: title, place: nil, calendar: calendar, forWhom: [], note: nil, kind: nil, status: nil, gone: false,
                      madeBy: nil, repeats: false, moved: false, zoneNotKnown: nil)
}

private func todo(_ id: String, due: String? = nil, target: Bool = false, weekOf: String? = nil, repeats: Bool = false, done: Bool = false,
          open: Bool = true, stopped: TodoStopped? = nil, title: String? = nil) -> DueTodo {
    DueTodo(id: id, title: title ?? id, who: nil, due: due.map(day), target: target, weekOf: weekOf.map(day), showsFrom: nil, showing: true,
            overdue: false, done: done, repeats: repeats, lastDone: nil, open: open, stopped: stopped, about: [])
}

final class TodayLogicTests: XCTestCase {

    @MainActor
    func testUndoReturnsAnOpenRowThatCanBeCheckedAgain() {
        let holding = DoneHolding()
        let row = todo("pack")
        holding.done(row, in: [row], key: "needs", keep: true, reduceMotion: false) {}
        XCTAssertTrue(holding.isHeld(row.id))
        XCTAssertEqual(holding.list([], key: "needs"), [row])
        // Undo (or a failed save) clears the strike before the list is read again.
        TodayModel.shared.struck.remove(row.id)
        XCTAssertFalse(holding.isHeld(row.id))
        XCTAssertTrue(holding.list([], key: "needs").isEmpty)
        holding.done(row, in: [row], key: "needs", keep: true, reduceMotion: false) {}
        XCTAssertTrue(holding.isHeld(row.id))
        XCTAssertEqual(holding.list([row], key: "needs"), [row])
        holding.releaseKept()
        XCTAssertFalse(holding.isHeld(row.id))
    }

    func testTimes() {
        expect(TodayWords.time(item("2026-11-26T09:00", "2026-11-26T10:00")), "9 to 10 am", "same half, whole hours")
        expect(TodayWords.time(item("2026-11-26T17:00", "2026-11-26T18:00")), "5 to 6 pm", "evening")
        expect(TodayWords.time(item("2026-11-26T11:00", "2026-11-26T12:30")), "11 am to 12:30 pm", "across noon")
        expect(TodayWords.time(item("2026-11-26T09:15", "2026-11-26T09:45")), "9:15 to 9:45 am", "minutes")
        expect(TodayWords.time(item("2026-11-26T09:00", "2026-11-26T09:00")), "9:00 am", "no length")
        expect(TodayWords.time(item("2026-11-26T00:00", "2026-11-26T01:00")), "12 to 1 am", "midnight is 12 am")
        expect(TodayWords.time(item("2026-11-26", "2026-11-27", allDay: true)), "All day", "all day")
        let nb = "\u{00A0}"
        expect(TodayWords.column(item("2026-11-26T17:00", "2026-11-26T18:00")), "5 to 6\(nb)pm", "a range, breakable only at \"to\"")
        expect(TodayWords.column(item("2026-11-26T16:30", "2026-11-26T17:15")), "4:30 to 5:15\(nb)pm", "a long range is never cut to its start")
        expect(TodayWords.column(item("2026-11-26T11:00", "2026-11-26T12:30")), "11\(nb)am to 12:30\(nb)pm", "across noon")
        expect(TodayWords.column(item("2026-11-26T21:30", "2026-11-27T00:30")), "9:30\(nb)pm to 12:30\(nb)am", "crossing midnight, the same form")
        expect(TodayWords.column(item("2026-11-26T21:30", "2026-11-26T21:30")), "9:30\(nb)pm", "no length: the start alone")
        expect(TodayWords.column(item("2026-11-26", "2026-11-27", allDay: true)), "All\(nb)day", "all day, whole")
        expect(TodayWords.when(item("2026-11-26T09:00", "2026-11-26T10:00")), "Thursday, November 26, 9 to 10 am", "the sheet's line")
        expect(TodayWords.when(item("2026-11-26", "2026-11-27", allDay: true)), "Thursday, November 26, all day", "an all-day sheet line")
        expect(TodayWords.title(item("2026-11-26T13:00", "2026-11-26T14:00", title: nil, calendar: work)), "Jo is busy", "busy only")
        expect(TodayWords.dayName(day("2026-11-24"), today: day("2026-11-24")), "today", "Add to today")
        expect(TodayWords.dayName(day("2026-11-25"), today: day("2026-11-24")), "tomorrow", "Add to tomorrow")
        expect(TodayWords.dayName(day("2026-11-26"), today: day("2026-11-24")), "Thursday", "Add to Thursday")
        expect(TodayWords.dayName(day("2026-12-01"), today: day("2026-11-24")), "December 1", "a week on names the date, not a second Tuesday")
        expect(TodayWords.dayName(day("2026-11-20"), today: day("2026-11-24")), "November 20", "a past day names the date")
        expect(TodayWords.stripLetter(day("2026-11-24")), "T", "the strip's letter")
        expect(TodayWords.compactDay(day("2026-11-28")), "Sat, Nov 28", "the compact day title")
        expect(TodayWords.shortDay(day("2026-11-28")), "Sat 28", "the day taps")
        expect(TodayWords.monthTitle(year: 2026, month: 11), "November 2026", "Month's heading")
    }

    func testOvernightAndLong() {
        let late = item("2026-11-27T22:00", "2026-11-28T01:00")
        expect(TodayWords.time(late), "10 pm to 1 am", "crossing midnight reads as a range")
        expect(TodayWords.until(late, on: day("2026-11-27")), nil, "no until on its first day")
        expect(TodayWords.until(late, on: day("2026-11-28")), "Until 1 am", "until on the next morning")
        let toMidnight = item("2026-11-27T23:00", "2026-11-28T00:00")
        expect(TodayWords.time(toMidnight), "11 pm to 12 am", "to midnight")
        expect(AgendaPlacing.days(toMidnight).map { $0.lowerBound...$0.upperBound }, day("2026-11-27")...day("2026-11-27"), "ending at midnight stays on its day")
        let trip = item("2026-11-27T18:00", "2026-11-29T14:00", title: "Cabin")
        expect(TodayWords.time(trip), "From 6 pm", "longer than a day")
        expect(TodayWords.until(trip, on: day("2026-11-27")), "Until Sunday, November 29, 2 pm", "its end said on its first day")
        expect(TodayWords.until(trip, on: day("2026-11-28")), "Until Sunday, November 29, 2 pm", "and on a middle day")
        expect(TodayWords.until(trip, on: day("2026-11-29")), "Until 2 pm", "and on its last day")
        let dayAndABit = item("2026-11-27T18:00", "2026-11-28T20:00")
        expect(TodayWords.time(dayAndABit), "From 6 pm", "over 24 hours across one midnight")
        let holiday = item("2026-11-26", "2026-11-28", allDay: true, title: "Thanksgiving break")
        expect(TodayWords.until(holiday, on: day("2026-11-26")), "Until Friday, November 27", "a two-day all-day event")
        expect(TodayWords.when(holiday), "Thursday, November 26 to Friday, November 27", "its sheet line")
        expect(TodayWords.until(item("2026-11-26", "2026-11-27", allDay: true), on: day("2026-11-26")), nil, "one day has no until")
    }

    func testPlacing() {
        let today = day("2026-11-24")
        let items = [
            item("2026-11-23", "2026-11-26", allDay: true, title: "Gran visiting", id: "gran"),
            item("2026-11-24T09:00", "2026-11-24T10:00", id: "dentist"),
            item("2026-11-24", "2026-11-25", allDay: true, title: "Bin day", id: "bins"),
            item("2026-11-26T22:00", "2026-11-27T01:00", id: "late"),
            item("2026-11-27", "2026-11-30", allDay: true, title: "Cabin", id: "cabin"),
            item("2026-11-23T08:00", "2026-11-23T09:00", id: "past"),
        ]
        let days = AgendaPlacing.byDay(items, from: today)
        expect(days.map(\.day), [day("2026-11-24"), day("2026-11-26"), day("2026-11-27")], "days with nothing left out; each item once")
        expect(days[0].items.map(\.event), ["gran", "bins", "dentist"], "what began earlier, then all day, then by time")
        expect(days.flatMap(\.items).filter { $0.event == "cabin" }.count, 1, "a three-day event isn't repeated across days")
        expect(days.flatMap(\.items).contains { $0.event == "past" }, false, "yesterday's event is left out")
        expect(AgendaPlacing.on(day("2026-11-27"), items).map(\.event), ["late", "cabin"], "a day's page shows what spills into it")
        expect(AgendaPlacing.on(day("2026-11-25"), items).map(\.event), ["gran"], "a middle day of a stay")
        expect(AgendaPlacing.byDay(items, from: today, through: day("2026-11-26")).map(\.day), [day("2026-11-24"), day("2026-11-26")], "a range's last day")

        // In the evening in Chicago, the moment is already tomorrow in UTC: the wall day decides.
        let evening = item("2026-11-24T20:00", "2026-11-24T21:00", id: "evening")
        expect(Day(evening.startsAt.date, in: .gmt), day("2026-11-25"), "the moment is the next day in UTC")
        expect(AgendaPlacing.byDay([evening], from: today).map(\.day), [today], "but it shows on the household's day")
    }

    func testChangesOfClocks() {
        // March 8, 2026: Chicago's clocks go from 2 am to 3 am. The core gives wall times; a 1:30 to 3:30 event is
        // one hour long and still drawn from 1:30 to 3:30 on the 8th.
        let spring = item("2026-03-08T01:30", "2026-03-08T03:30")
        expect(spring.endsAt.date.timeIntervalSince(spring.startsAt.date), 3600, "an hour long across the change")
        expect(TodayWords.time(spring), "1:30 to 3:30 am", "said in wall times")
        expect(AgendaPlacing.minutes(spring, on: day("2026-03-08"))!.start, 90, "drawn from 1:30")
        expect(AgendaPlacing.minutes(spring, on: day("2026-03-08"))!.end, 210, "to 3:30")
        // November 1, 2026: 2 am back to 1 am. A 1 to 3 am event is three hours long, on one day.
        let fall = item("2026-11-01T01:00", "2026-11-01T03:00")
        expect(TodayWords.time(fall), "1 to 3 am", "fall back")
        expect(AgendaPlacing.days(fall).map { $0.lowerBound...$0.upperBound }, day("2026-11-01")...day("2026-11-01"), "on its day")
        // An all-day event on the day of the change is one day, not two (its moments are 25 hours apart).
        let allDay = item("2026-11-01", "2026-11-02", allDay: true)
        expect(allDay.endsAt.date.timeIntervalSince(allDay.startsAt.date), 25 * 3600, "25 hours on the wall clock's day")
        expect(AgendaPlacing.byDay([allDay], from: day("2026-10-31")).map(\.day), [day("2026-11-01")], "one day")
        expect(TodayWords.until(allDay, on: day("2026-11-01")), nil, "no until")
        // A date picker's day survives a zone whose midnight is skipped (Santiago, September 6, 2026).
        let santiago = TimeZone(identifier: "America/Santiago")!
        expect(Day(TodayDays.noon(day("2026-09-06"), in: santiago), in: santiago), day("2026-09-06"), "noon keeps the day")
        expect(Day(TodayDays.noon(day("2026-03-08"), in: chicago), in: chicago), day("2026-03-08"), "and in Chicago")
    }

    func testWeeksAndMonths() {
        let tue = day("2026-11-24")
        expect(TodayDays.weekStart(of: tue, weekStarts: "sunday"), day("2026-11-22"), "a Sunday week")
        expect(TodayDays.weekStart(of: tue, weekStarts: "monday"), day("2026-11-23"), "a Monday week")
        expect(TodayDays.weekStart(of: tue, weekStarts: nil), day("2026-11-23"), "no setting reads as Monday")
        expect(TodayDays.weekStart(of: day("2026-11-22"), weekStarts: "sunday"), day("2026-11-22"), "Sunday starts its own week")
        expect(TodayDays.weekStart(of: day("2026-11-22"), weekStarts: "monday"), day("2026-11-16"), "Sunday ends a Monday week")
        expect(TodayDays.week(of: day("2026-12-30"), weekStarts: "sunday").last, day("2027-01-02"), "a week across the new year")
        expect(TodayDays.week(of: day("2026-03-08"), weekStarts: "sunday").count, 7, "seven days in the week of a change of clocks")
        expect(TodayDays.daysIn(year: 2028, month: 2), 29, "a leap February")
        expect(TodayDays.daysIn(year: 2026, month: 2), 28, "February")
        let feb = TodayDays.monthGrid(year: 2026, month: 2, weekStarts: "sunday")
        expect(feb.count, 4, "February 2026 fills four Sunday weeks exactly")
        expect(feb[0][0], day("2026-02-01"), "it starts on a Sunday")
        let febMon = TodayDays.monthGrid(year: 2026, month: 2, weekStarts: "monday")
        expect(febMon.count, 5, "five Monday weeks")
        expect(febMon[0][6], day("2026-02-01"), "the 1st is the first week's Sunday")
        expect(febMon[0][0], nil, "days outside the month are empty")
        let nov = TodayDays.monthGrid(year: 2026, month: 11, weekStarts: "sunday")
        expect(nov.flatMap { $0 }.compactMap { $0 }.count, 30, "November's 30 days")
        expect(TodayDays.month(2026, 12, adding: 1).year, 2027, "December to January")
        expect(TodayDays.month(2026, 1, adding: -1).month, 12, "January back to December")
    }

    func testDayPage() {
        let d = day("2026-11-26")
        expect(AgendaPlacing.isTopOfDay(item("2026-11-26", "2026-11-27", allDay: true), on: d), true, "all day at the top")
        expect(AgendaPlacing.isTopOfDay(item("2026-11-26T09:00", "2026-11-26T10:00"), on: d), false, "timed on the hours")
        expect(AgendaPlacing.isTopOfDay(item("2026-11-25T22:00", "2026-11-26T01:00"), on: d), true, "spilled over from yesterday")
        expect(AgendaPlacing.isTopOfDay(item("2026-11-26T22:00", "2026-11-27T01:00"), on: d), false, "a late one starts on the hours")
        expect(AgendaPlacing.minutes(item("2026-11-26T22:00", "2026-11-27T01:00"), on: d)!.end, 1440, "cut at midnight")
        let cols = AgendaPlacing.columns([("a", 540, 600), ("b", 570, 630), ("c", 600, 660), ("d", 700, 760)])
        expect(cols["a"]!.of, 2, "overlapping sit side by side")
        expect(cols["b"]!.column, 1, "the second takes the next column")
        expect(cols["c"]!.column, 0, "a free column is reused")
        expect(cols["d"]!.of, 1, "one alone has the whole width")
    }

    func testNeedsYou() {
        let list = [todo("a", due: "2026-11-24"), todo("b", due: "2026-11-20"), todo("c"), todo("d"), todo("e"), todo("f")]
        let pick = NeedsYou.pick(list)
        expect(pick.rows.map(\.id), ["a", "b", "c", "d", "e"], "dated first, then up to three undated, five at most")
        expect(pick.more, 0, "the fourth undated isn't counted as more")
        let many = (1...7).map { todo("t\($0)", due: "2026-11-24") } + [todo("x")]
        let p2 = NeedsYou.pick(many)
        expect(p2.rows.count, 5, "five rows")
        expect(p2.more, 3, "\"3 more\"")
        expect(NeedsYou.pick([todo("s", due: "2026-11-24", stopped: .eventCancelled)]).rows.count, 0, "a stopped one isn't shown")
        expect(NeedsYou.pick([]).rows.isEmpty, true, "nothing needs you")
        let held = Holding.merge([todo("a"), todo("c")], held: [(todo("b", done: true), 1)])
        expect(held.map(\.id), ["a", "b", "c"], "a done row holds its place")
        expect(Holding.merge([todo("a")], held: [(todo("z"), 9)]).map(\.id), ["a", "z"], "a held row past the end goes last")
    }

    func testGroups() {
        let today = day("2026-11-24")
        let list = [todo("later", due: "2026-12-10"), todo("over", due: "2026-11-20"), todo("week", due: "2026-11-27"),
                    todo("any"), todo("done", due: "2026-11-24", done: true), todo("ended", due: "2026-11-25", open: false),
                    todo("nextweek", due: "2026-11-29")]
        let g = TodoGroups.group(list, today: today, weekStarts: "sunday")
        expect(g.map(\.group.rawValue), ["Today", "This week", "Later", "Anytime"], "the groups, in order, empty ones left out")
        expect(g[0].todos.map(\.id), ["over"], "today holds what's overdue")
        expect(g[1].todos.map(\.id), ["week"], "this week to Saturday")
        expect(g[2].todos.map(\.id), ["nextweek", "later"], "Sunday starts next week")
        let gm = TodoGroups.group(list, today: today, weekStarts: "monday")
        expect(gm[1].todos.map(\.id), ["week", "nextweek"], "a Monday week holds Sunday")
        func sheet(_ id: String, _ on: String?, skipped: Bool = false) -> TodoSheet {
            TodoSheet(id: id, title: id, note: nil, who: nil, status: "open", showsBefore: nil, gone: false, timing: .none, appointment: nil,
                      about: [], addedBy: nil, due: nil, ticks: on.map { [Tick(id: "t" + id, on: day($0), by: nil, skipped: skipped)] } ?? [])
        }
        let lately = TodoGroups.doneLately([sheet("old", "2026-10-01"), sheet("new", "2026-11-23"), sheet("mid", "2026-11-15"), sheet("skip", "2026-11-23", skipped: true)], today: today)
        expect(lately.map(\.id), ["new", "mid"], "the last two weeks, newest first, skips aren't done")
    }

    func testTodoWords() {
        let today = day("2026-11-24")
        let none: (Timing) -> String? = { _ in nil }
        expect(TodoWords.line(todo("a", due: "2026-11-24"), timing: .on(due: today), today: today, name: none), "Due today", "due today")
        expect(TodoWords.line(todo("a", due: "2027-03-31"), timing: .on(due: day("2027-03-31")), today: today, name: none), "By March 31", "by a day")
        expect(TodoWords.line(todo("a", due: "2026-11-20"), timing: nil, today: today, name: none), "Was due Friday", "a passed day, calmly, never \"overdue\"")
        expect(TodoWords.line(todo("a", due: "2026-11-23"), timing: nil, today: today, name: none), "Was due yesterday", "yesterday")
        expect(TodoWords.line(todo("a", due: "2026-11-17"), timing: nil, today: today, name: none), "Was due November 17", "a week or more back: the date")
        expect(TodoWords.line(todo("a", due: "2026-11-18"), timing: nil, today: today, name: none), "Was due Wednesday", "six days back: the weekday")
        expect(TodoWords.line(todo("g", due: "2026-11-20", target: true, weekOf: "2026-11-16", repeats: true), timing: nil, today: today, name: none),
               "Was due Friday", "a repeating one whose day passed says so too")
        expect(Wording.wasDue(day("2026-11-22"), today: today), "Was due Sunday", "the one wording every platform calls")
        expect(TodoWords.line(todo("a", due: "2026-11-26"), timing: .beforeEvent(event: "e", occurrence: nil, daysBefore: 2), today: today,
                              name: { _ in "Alex's birthday party" }), "Thursday, 2 days before Alex's birthday party", "before an event, with its day")
        expect(TodoWords.line(todo("a", due: "2026-12-07"), timing: .beforeTodo(todo: "g", daysBefore: 14), today: today,
                              name: { _ in "Take Biscuit to the groomer" }), "December 7, 2 weeks before Take Biscuit to the groomer", "before another to-do, with its day")
        expect(TodoWords.line(todo("g", due: "2026-11-26", target: true, weekOf: "2026-11-23", repeats: true),
                              timing: .repeats(every: Length(8, .weeks)!, firstDue: nil), today: today, name: none),
               "Every 8 weeks, next the week of November 23", "a repeating to-do's target")
        expect(TodoWords.line(todo("g", due: "2026-12-02", repeats: true), timing: .repeats(every: Length(8, .weeks)!, firstDue: nil), today: today, name: none),
               "Every 8 weeks, next December 2", "booked, a date")
        expect(TodoWords.line(todo("a"), timing: TimingNone.none, today: today, name: none), nil, "no day, no second line")
        expect(TodoWords.line(todo("s", due: "2026-11-26", stopped: .eventCancelled), timing: nil, today: today, name: none), "Its event was cancelled", "stopped, with why")
        expect(TodoWords.every(Length(1, .weeks)!), "Every week", "every week")
        expect(TodoWords.every(Length(3, .months)!), "Every 3 months", "every 3 months")
        expect(TodoWords.before(0), "The same day as", "the same day")
        expect(TodoWords.before(1), "The day before", "the day before")
        expect(TodoWords.before(7), "A week before", "a week before")
        expect(TodoWords.before(10), "10 days before", "ten days")
        let groom = TodoSheet(id: "g", title: "Take Biscuit to the groomer", note: nil, who: nil, status: "open", showsBefore: Length(1, .weeks), gone: false,
                              timing: .repeats(every: Length(8, .weeks)!, firstDue: nil), appointment: nil, about: [], addedBy: nil,
                              due: todo("g", due: "2026-11-28", target: true, weekOf: "2026-11-22", repeats: true),
                              ticks: [Tick(id: "t2", on: day("2026-10-03"), by: "jo", skipped: false), Tick(id: "t1", on: day("2026-08-08"), by: "sam", skipped: true)])
        let names: (RowID?) -> String? = { ["jo": "Jo", "sam": "Sam"][$0 ?? ""] }
        expect(TodoWords.sentence(groom, today: today, name: none, person: names),
               "Every 8 weeks. Last done October 3, by Jo. Next: the week of November 22.", "the sheet's sentence")
        let late = TodoSheet(id: "l", title: "Book Biscuit's grooming", note: nil, who: nil, status: "open", showsBefore: nil, gone: false,
                             timing: .beforeTodo(todo: "g", daysBefore: 7), appointment: nil, about: [], addedBy: nil,
                             due: todo("l", due: "2026-11-22"), ticks: [])
        expect(TodoWords.sentence(late, today: today, name: { _ in "Take Biscuit to the groomer" }, person: names),
               "A week before \u{2018}Take Biscuit to the groomer\u{2019}. Was\u{00A0}due\u{00A0}Sunday.", "a passed day on the sheet, the other to-do quoted, kept whole")
        let soon = TodoSheet(id: "s", title: "Pack", note: nil, who: nil, status: "open", showsBefore: nil, gone: false,
                             timing: .on(due: day("2026-11-30")), appointment: nil, about: [], addedBy: nil, due: todo("s", due: "2026-11-30"), ticks: [])
        expect(TodoWords.sentence(soon, today: today, name: none, person: names), "By\u{00A0}Monday, November 30.", "By kept with its day")
        expect(TodoWords.history(groom.ticks[0], person: names), "Done October 3, by Jo", "history, done")
        expect(TodoWords.history(groom.ticks[1], person: names), "Skipped August 8, by Sam", "history, skipped")
        expect(TodoWords.doneNote(after: todo("g", due: "2027-01-28", target: true, weekOf: "2027-01-25", repeats: true), repeats: true),
               "Done. Next: the week of January 25.", "the note after a repeating one")
        expect(TodoWords.doneNote(after: nil, repeats: false), "Done", "the note after a one-off")
        expect(TodoWords.skippedNote(after: todo("g", due: "2027-01-28", target: true, weekOf: "2027-01-25", repeats: true)),
               "Skipped. Next: the week of January 25.", "the note after skipping")
        expect(OfferHiding.hidden(until: OfferHiding.until(swipedOn: today), today: today.adding(days: 6)), true, "hidden for a week")
        expect(OfferHiding.hidden(until: OfferHiding.until(swipedOn: today), today: today.adding(days: 7)), false, "back after a week")
    }

    func testEditingKeepsWholeDaysAndDetectsOnlyChangedDrafts() throws {
        let trip = item("2026-12-04T09:07", "2026-12-06T09:07", calendar: nil)
        let opened = EventDraft(editing: trip)
        var draft = opened
        draft.forWhom.insert("sam")
        XCTAssertNotEqual(opened, draft)
        draft.forWhom = []
        XCTAssertEqual(opened, draft)
        draft.moveStart(to: (22, 5))
        XCTAssertNotEqual(opened, draft)
        let moved = try XCTUnwrap(draft.event(editing: trip))
        XCTAssertEqual(moved.starts.description, "2026-12-04T22:05")
        XCTAssertEqual(moved.ends.description, "2026-12-06T22:05")
        draft.moveStart(to: (9, 7))
        XCTAssertEqual(opened, draft)
        draft.title = "   "
        XCTAssertNil(draft.event(editing: trip))
    }

    func testAdding() {
        let d = day("2026-11-26")
        let t = EventTimes.times(day: d, allDay: false, start: (9, 0), end: (10, 0))!
        expect(t.starts.description, "2026-11-26T09:00", "starts")
        expect(t.ends.description, "2026-11-26T10:00", "ends")
        let late = EventTimes.times(day: d, allDay: false, start: (23, 0), end: (0, 30))!
        expect(late.ends.description, "2026-11-27T00:30", "an end before the start is the next day")
        let allDay = EventTimes.times(day: d, allDay: true, start: (9, 0), end: (10, 0))!
        expect(allDay.ends.description, "2026-11-27", "all day ends the day after")
        // Editing an event of several days keeps its length: a title fix saves the same time, so no time is sent.
        let weekend = (starts: EventStart("2026-11-27")!, ends: EventStart("2026-11-30")!)
        let extra = EventTimes.extraDays(starts: weekend.starts, ends: weekend.ends)
        expect(extra, 2, "all day Friday to Sunday is two days more than one")
        let kept = EventTimes.times(day: day("2026-11-27"), allDay: true, start: (9, 0), end: (10, 0), extraDays: extra)!
        expect([kept.starts, kept.ends], [weekend.starts, weekend.ends], "an all-day weekend stays a weekend")
        let moved = EventTimes.times(day: day("2026-12-04"), allDay: true, start: (9, 0), end: (10, 0), extraDays: extra)!
        expect(moved.ends.description, "2026-12-07", "moved a week on, still three days")
        let trip = (starts: EventStart("2026-11-27T18:00")!, ends: EventStart("2026-11-29T10:00")!)
        let tripExtra = EventTimes.extraDays(starts: trip.starts, ends: trip.ends)
        expect(tripExtra, 1, "Friday 6 pm to Sunday 10 am crosses one midnight more than the form says")
        let tripKept = EventTimes.times(day: day("2026-11-27"), allDay: false, start: (18, 0), end: (10, 0), extraDays: tripExtra)!
        expect([tripKept.starts, tripKept.ends], [trip.starts, trip.ends], "a timed trip keeps its end")
        let lateKept = EventTimes.extraDays(starts: EventStart("2026-11-26T23:00")!, ends: EventStart("2026-11-27T00:30")!)
        expect(lateKept, 0, "crossing one midnight is the form's own")
        expect(EventTimes.extraDays(starts: EventStart("2026-11-26T09:00")!, ends: EventStart("2026-11-27T09:00")!), 0, "a whole day ending at the same time")
        expect(EventTimes.extraDays(starts: EventStart("2026-11-26")!, ends: EventStart("2026-11-27")!), 0, "one all-day day")
        expect(EventTimes.startHour(now: wall("2026-11-24T14:20")), 15, "the next hour")
        expect(EventTimes.startHour(now: wall("2026-11-24T23:20")), 23, "late in the evening stays on the day")
        expect(EventTimes.dayTaps(today: day("2026-11-24")), [day("2026-11-24"), day("2026-11-25"), day("2026-11-26"), day("2026-11-27")], "four day taps")
        expect(EventRepeat.fortnightly.pattern, "FREQ=WEEKLY;INTERVAL=2", "every 2 weeks")
        let rep = TodoWhen.repeats(every: Length(8, .weeks)!, lastDone: day("2026-10-03"), firstDue: day("2026-12-01")).timing
        expect(rep.lastDone, day("2026-10-03"), "last done is kept as a tick")
        expect(rep.timing, .repeats(every: Length(8, .weeks)!, firstDue: nil), "with a last time, no first date")
        let notSure = TodoWhen.repeats(every: Length(8, .weeks)!, lastDone: nil, firstDue: day("2026-12-01")).timing
        expect(notSure.timing, .repeats(every: Length(8, .weeks)!, firstDue: day("2026-12-01")), "Not sure asks for the first")
        expect(TodoWhen.beforeEvent(event: "e", occurrence: "2026-12-01T17:00", daysBefore: 2).timing.timing,
               .beforeEvent(event: "e", occurrence: .at(wall("2026-12-01T17:00")), daysBefore: 2), "one occurrence of a repeat")
        expect(TodoWhen.none.hasDay, false, "no particular day")
        expect(TodoWhen.repeats(every: Length(1, .weeks)!, lastDone: nil, firstDue: nil).hasDay, false, "repeating with nothing known")
        expect(StartShowing.onTheDay.length, nil, "on the day")
        expect(StartShowing.weekBefore.length, Length(1, .weeks), "a week before")
    }
}

/// `.none` alone is ambiguous with Optional's in an argument of type `Timing?`.
private enum TimingNone { static let none: Timing = .none }

private func rule(_ f: String?, every n: Int = 1, days: [String] = [], position: Int? = nil, monthDays: [Int] = [], months: [Int] = [],
                  until: String? = nil, count: Int? = nil, complicated: Bool = false) -> RepeatRule {
    RepeatRule(frequency: f, interval: n, weekdays: days, position: position, daysOfMonth: monthDays, months: months,
               until: until.map(day), count: count, complicated: complicated)
}

final class RepeatWordsTests: XCTestCase {
    func testEachShape() {
        let w = { (r: RepeatRule) in RepeatWords.words(r, weekStarts: "sunday") }
        XCTAssertEqual(w(rule("weekly", days: ["tuesday"])), "Every Tuesday")
        XCTAssertEqual(w(rule("weekly", every: 2, days: ["thursday", "monday"])), "Every 2 weeks on Monday and Thursday")
        XCTAssertEqual(w(rule("monthly", monthDays: [9])), "Every month on the 9th")
        XCTAssertEqual(w(rule("monthly", monthDays: [1, 23])), "Every month on the 1st and the 23rd")
        XCTAssertEqual(w(rule("monthly", monthDays: [-1])), "Every month on the last day")
        XCTAssertEqual(w(rule("monthly", every: 3, monthDays: [12])), "Every 3 months on the 12th")
        XCTAssertEqual(w(rule("monthly", days: ["tuesday"], position: 2)), "The second Tuesday of every month")
        XCTAssertEqual(w(rule("monthly", days: ["friday"], position: -1)), "The last Friday of every month")
        XCTAssertEqual(w(rule("monthly", days: ["monday", "tuesday", "wednesday", "thursday", "friday"], position: -1)), "The last weekday of every month")
        XCTAssertEqual(w(rule("yearly")), "Every year")
        XCTAssertEqual(w(rule("yearly", every: 2)), "Every 2 years")
        XCTAssertEqual(w(rule("daily")), "Every day")
        XCTAssertEqual(w(rule("daily", every: 3)), "Every 3 days")
        XCTAssertEqual(w(rule("weekly", days: ["tuesday"], until: "2027-03-09")), "Every Tuesday until March 9")
        XCTAssertEqual(w(rule("weekly", days: ["tuesday"], count: 12)), "Every Tuesday, 12 times")
        XCTAssertEqual(w(rule("weekly", complicated: true)), "Repeats")
        XCTAssertEqual(w(rule(nil)), "Repeats", "a pattern the core doesn't read")
    }

    func testNothingButAFrequency() {
        XCTAssertEqual(RepeatWords.words(rule("weekly"), weekStarts: nil), "Every week")
        XCTAssertEqual(RepeatWords.words(rule("monthly"), weekStarts: nil), "Every month")
        XCTAssertEqual(RepeatWords.words(rule("weekly", every: 2), weekStarts: nil), "Every 2 weeks")
    }

    func testWeekdaysInTheHouseholdsOrder() {
        let r = rule("weekly", days: ["sunday", "saturday", "monday"])
        XCTAssertEqual(RepeatWords.words(r, weekStarts: "sunday"), "Every Sunday, Monday, and Saturday")
        XCTAssertEqual(RepeatWords.words(r, weekStarts: "monday"), "Every Monday, Saturday, and Sunday")
    }

    func testTheFormsChoice() {
        let tuesday = day("2026-11-24")
        XCTAssertEqual(RepeatWords.choice(nil, start: tuesday), .never)
        XCTAssertEqual(RepeatWords.choice(rule("weekly", days: ["tuesday"]), start: tuesday), .weekly)
        XCTAssertEqual(RepeatWords.choice(rule("weekly", every: 2, days: ["tuesday"]), start: tuesday), .fortnightly)
        XCTAssertEqual(RepeatWords.choice(rule("weekly", days: ["monday", "thursday"]), start: tuesday), nil, "two days the form can't say")
        XCTAssertEqual(RepeatWords.choice(rule("monthly", monthDays: [24]), start: tuesday), .monthly)
        XCTAssertEqual(RepeatWords.choice(rule("monthly", days: ["tuesday"], position: 4), start: tuesday), nil)
        XCTAssertEqual(RepeatWords.choice(rule("yearly", monthDays: [24], months: [11]), start: tuesday), .yearly)
        XCTAssertEqual(RepeatWords.choice(rule("daily"), start: tuesday), .daily)
        XCTAssertEqual(RepeatWords.choice(rule("weekly", days: ["tuesday"], count: 5), start: tuesday), nil, "a count the form can't say")
        XCTAssertEqual(RepeatWords.choice(rule(nil, complicated: true), start: tuesday), nil)
    }
}


final class TesterRoundTests: XCTestCase {
    // Item 1: Edit fills the form from the timing and saves the same timing back, for each kind.
    func testEditRoundTrips() {
        let kinds: [Timing] = [
            .none,
            .on(due: day("2026-12-01")),
            .beforeEvent(event: "e1", occurrence: nil, daysBefore: 2),
            .beforeEvent(event: "e1", occurrence: .at(wall("2026-12-03T17:00")), daysBefore: 1),
            .beforeTodo(todo: "t1", daysBefore: 7),
            .repeats(every: Length(8, .weeks)!, firstDue: nil),
            .repeats(every: Length(1, .months)!, firstDue: day("2026-12-28")),
        ]
        for t in kinds {
            let back = TodoWhen.from(t).timing
            XCTAssertEqual(back.timing, t, "round trip of \(t)")
            XCTAssertNil(back.lastDone, "Edit never records a tick")
        }
    }

    // Item 1: Not done after all takes back the latest tick or skip.
    func testUntick() {
        func sheet(_ timing: Timing, done: Bool, ticks: [Tick]) -> TodoSheet {
            TodoSheet(id: "t", title: "T", note: nil, who: nil, status: "open", showsBefore: nil, gone: false, timing: timing, appointment: nil,
                      about: [], addedBy: nil, due: todo("t", repeats: timing.repeats, done: done), ticks: ticks)
        }
        let oneOff = sheet(.none, done: true, ticks: [Tick(id: "k1", on: day("2026-11-23"), by: "jo", skipped: false)])
        XCTAssertTrue(Untick.offered(oneOff))
        XCTAssertEqual(Untick.latest(oneOff)?.id, "k1")
        XCTAssertEqual(Untick.words(oneOff), "Not done after all")
        let open = sheet(.none, done: false, ticks: [])
        XCTAssertFalse(Untick.offered(open), "nothing to take back")
        let rep = sheet(.repeats(every: Length(1, .months)!, firstDue: nil), done: false,
                        ticks: [Tick(id: "s2", on: day("2026-11-23"), by: "sam", skipped: true), Tick(id: "k1", on: day("2026-10-03"), by: "jo", skipped: false)])
        XCTAssertTrue(Untick.offered(rep), "a repeating one is never done, but its latest can be taken back")
        XCTAssertEqual(Untick.latest(rep)?.id, "s2", "the latest first")
        XCTAssertEqual(Untick.words(rep), "Not skipped after all")
    }

    // Item 7: the agenda's "Later" break.
    func testLaterBreak() {
        let today = day("2026-11-23")
        let days = [today, day("2026-11-26"), day("2026-12-20"), day("2027-03-23"), day("2027-03-30"), day("2027-09-23")]
        XCTAssertEqual(AgendaBreaks.layout(days, today: today), [
            .day(today), .day(day("2026-11-26")), .day(day("2026-12-20")),
            .later, .month(year: 2027, month: 3), .day(day("2027-03-23")), .day(day("2027-03-30")),
            .month(year: 2027, month: 9), .day(day("2027-09-23")),
        ])
        XCTAssertEqual(AgendaBreaks.layout([today], today: today), [.day(today)], "nothing far off, no heading")
    }

    // The agenda as flat rows: a day is its heading, what's at its top, its to-dos, then its timed events; the list
    // holds them through a day, never ending on "Later" or a month's name.
    func testAgendaRows() {
        let today = day("2026-11-23")
        let allDay = item("2026-11-23", "2026-11-24", allDay: true, title: "Fair", id: "fair")
        let timed = item("2026-11-23T09:00", "2026-11-23T10:00", title: "Swim", id: "swim")
        let far = item("2027-03-02T09:00", "2027-03-02T10:00", title: "Trip", id: "trip")
        let todo = DueTodo(id: "pack", title: "Pack", who: nil, due: today, target: false, weekOf: nil, showsFrom: nil, showing: true, overdue: false,
                           done: false, repeats: false, lastDone: nil, open: true, stopped: nil, about: [])
        let days: [Day: (items: [AgendaItem], todos: [DueTodo])] = [today: ([timed, allDay], [todo]), day("2027-03-02"): ([far], [])]
        let layout = AgendaBreaks.layout([today, day("2027-03-02")], today: today)
        let rows = AgendaRows.flat(layout, days: days, heading: { TodayWords.dayHeading($0, today: today) },
                                   words: { item, d in EventWords(item, day: d) { _ in nil } })
        let words = rows.map { r -> String in
            switch r.kind {
            case .later: "later"
            case .month(_, _, let title): title
            case .heading(_, let title): title
            case .event(_, _, let w): w.column + " " + w.title
            case .todo(let t, _): t.title
            }
        }
        // Worked out with the rows: a row's body only places them.
        XCTAssertEqual(words.map { $0.replacingOccurrences(of: "\u{00A0}", with: " ") },
                       ["Today", "All day Fair", "Pack", "9 to 10 am Swim", "later", "March 2027", "Tuesday, March 2", "9 to 10 am Trip"])
        XCTAssertEqual(rows[0].id, AnyHashable(DayAnchor(day: today)), "a day's heading is where the agenda scrolls to")
        XCTAssertEqual(Set(rows.map(\.id)).count, rows.count, "every row its own")
        XCTAssertEqual(AgendaRows.shown(rows, through: day("2027-01-01")).count, 4, "through today: no Later left hanging")
        XCTAssertEqual(AgendaRows.shown(rows, through: day("2027-03-02")).count, rows.count)
        XCTAssertEqual(today.distance(to: day("2027-03-02")), 99)
        XCTAssertEqual(day("2026-11-25").distance(to: today), -2)
    }

    // Item 3: five-minute steps keep a time that isn't on one until it's changed.
    func testFiveMinuteSteps() {
        XCTAssertTrue(TimeSteps.keep(current: (9, 7), picked: (9, 5)) == (9, 7), "the picker showing 9:05 for 9:07 keeps 9:07")
        XCTAssertTrue(TimeSteps.keep(current: (9, 7), picked: (9, 30)) == (9, 30), "a new pick is taken")
        XCTAssertTrue(TimeSteps.keep(current: (15, 30), picked: (15, 30)) == (15, 30))
    }

    // Items 9 and 13: the day before something, and the skip note.
    func testWords() {
        let today = day("2026-11-23")
        XCTAssertEqual(TodoWords.line(todo("p", due: "2026-11-25"), timing: .beforeEvent(event: "e", occurrence: nil, daysBefore: 1), today: today,
                                      name: { _ in "Swim practice" }), "Wednesday, the day before Swim practice")
        XCTAssertEqual(TodoWords.line(todo("p", due: "2026-12-08"), timing: .beforeTodo(todo: "g", daysBefore: 14), today: today,
                                      name: { _ in "Take Biscuit to the groomer" }), "December 8, 2 weeks before Take Biscuit to the groomer")
        let next = todo("g", due: "2026-12-23", target: true, weekOf: "2026-12-20", repeats: true)
        XCTAssertEqual(TodoWords.skippedNote(after: next, every: Length(1, .months)!), "Skipped. Next: the week of December 20, a month from today.")
        XCTAssertEqual(TodoWords.skippedNote(after: next, every: Length(2, .weeks)!), "Skipped. Next: the week of December 20, 2 weeks from today.")
        XCTAssertEqual(TodoWords.skippedNote(after: todo("g", due: "2026-12-02", repeats: true), every: Length(1, .months)!),
                       "Skipped. Next: December 2.", "a booked date isn't counted from today")
    }
}

final class RenewTitleTests: XCTestCase {
    func testRenewTitles() {
        XCTAssertEqual(TodoWords.renew("Inspection due", thing: "the Skoda"), "Renew the Skoda's inspection")
        XCTAssertEqual(TodoWords.renew("Rabies shot due", thing: "Biscuit"), "Renew Biscuit's rabies shot")
        XCTAssertEqual(TodoWords.renew("Registration expires", thing: "the Honda"), "Renew the Honda's registration")
        XCTAssertEqual(TodoWords.renew("Warranty until", thing: "the fridge"), "Renew the fridge's warranty")
        XCTAssertEqual(TodoWords.renew("Passport", thing: "Jess"), "Renew Jess' passport")
    }
}

final class SecondTesterTests: XCTestCase {
    func testStripFollowsTheTop() {
        let today = day("2026-11-23")
        XCTAssertEqual(StripWeek.start(top: nil, today: today, weekStarts: "sunday"), day("2026-11-22"))
        XCTAssertEqual(StripWeek.start(top: day("2026-12-16"), today: today, weekStarts: "sunday"), day("2026-12-13"), "mid-December's week")
        XCTAssertEqual(StripWeek.start(top: day("2026-12-16"), today: today, weekStarts: "monday"), day("2026-12-14"))
        XCTAssertEqual(StripWeek.start(top: day("2026-11-20"), today: today, weekStarts: "sunday"), day("2026-11-22"), "never before this week")
        XCTAssertEqual(StripWeek.title(weekStart: day("2026-12-13")), "December 2026")
        XCTAssertEqual(StripWeek.title(weekStart: day("2026-11-29")), "November 29 \u{2013} December 5", "a week across two months says both")
    }

    func testSecondLine() {
        let nb = "\u{00A0}"
        XCTAssertEqual(TodayWords.secondLine(["Sam", "Theo"], place: "Clip Joint Barbers"), "Sam and Theo · Clip\(nb)Joint\(nb)Barbers")
        XCTAssertEqual(TodayWords.secondLine([], place: "Dr. Lee"), "Dr.\(nb)Lee")
        XCTAssertEqual(TodayWords.secondLine(["Eli"], place: nil), "Eli")
        let long = "Bright Smiles Pediatric Dentistry, 214 Alder St"
        XCTAssertEqual(TodayWords.secondLine([], place: long), long, "too long to fit whole: it breaks as words")
    }
}

final class ThirdTesterTests: XCTestCase {
    private func sheet(_ timing: Timing, done: Bool, ticks: [Tick]) -> TodoSheet {
        TodoSheet(id: "t", title: "Sign the ortho form", note: nil, who: nil, status: "open", showsBefore: nil, gone: false, timing: timing,
                  appointment: nil, about: [], addedBy: nil, due: todo("t", due: "2026-11-27", repeats: timing.repeats, done: done), ticks: ticks)
    }
    private let names: (RowID?) -> String? = { ["bea": "Bea", "tom": "Tom", "nell": "Nell"][$0 ?? ""] }

    func testOneOffTakesBackEveryTick() {
        // The core keeps each person's tick on a one-off: two can stand. One tap takes both back.
        let two = sheet(.on(due: day("2026-11-27")), done: true, ticks: [Tick(id: "k2", on: day("2026-11-23"), by: "tom", skipped: false),
                                                                       Tick(id: "k1", on: day("2026-11-23"), by: "bea", skipped: false)])
        XCTAssertEqual(Untick.toTakeBack(two).map(\.id), ["k2", "k1"])
        XCTAssertEqual(DoneLine.line(two, person: names), "Done November 23, by Bea and Tom", "one line for both")
        XCTAssertEqual(DoneLine.history(two).count, 0, "no separate done lines on a one-off")
        let rep = sheet(.repeats(every: Length(1, .months)!, firstDue: nil), done: false,
                        ticks: [Tick(id: "s2", on: day("2026-11-23"), by: "sam", skipped: true), Tick(id: "k1", on: day("2026-10-03"), by: "jo", skipped: false)])
        XCTAssertEqual(Untick.toTakeBack(rep).map(\.id), ["s2"], "a repeating one: only its latest")
        XCTAssertEqual(DoneLine.history(rep).count, 2)
    }

    func testNoStaleDoneLine() {
        // Its date changed after the tick: the core no longer counts it done, and the sheet says nothing of a done.
        let undone = sheet(.on(due: day("2026-11-27")), done: false, ticks: [Tick(id: "k1", on: day("2026-11-23"), by: "nell", skipped: false)])
        XCTAssertNil(DoneLine.line(undone, person: names))
        XCTAssertFalse(Untick.offered(undone), "nothing to take back on one that isn't done")
    }

    func testEditAsksOnlyWhenTheDayChanges() {
        let done = sheet(.on(due: day("2026-11-25")), done: true, ticks: [Tick(id: "k1", on: day("2026-11-23"), by: "nell", skipped: false)])
        XCTAssertTrue(DoneLine.editUndoes(done, newTiming: .on(due: day("2026-11-27"))), "a new day: ask")
        XCTAssertFalse(DoneLine.editUndoes(done, newTiming: .on(due: day("2026-11-25"))), "a title alone: nothing to ask")
        let open = sheet(.on(due: day("2026-11-25")), done: false, ticks: [])
        XCTAssertFalse(DoneLine.editUndoes(open, newTiming: .on(due: day("2026-11-27"))))
    }

    func testEveryoneHolderFirst() {
        func p(_ id: String) -> EntitySummary { EntitySummary(id: id, name: id, picture: nil, kind: "adult", kindLabel: nil) }
        XCTAssertEqual(DoneLine.people([p("bea"), p("jonah"), p("nell"), p("tom")], me: "nell").map(\.id), ["nell", "bea", "jonah", "tom"])
    }

    func testFoot() {
        XCTAssertEqual(EventFoot.from("Calendar"), "From your Calendar.")
        XCTAssertEqual(EventFoot.from("Family"), "From the Family calendar.")
        XCTAssertEqual(EventFoot.from(nil), "From its calendar.")
    }

    func testNotesLinks() {
        let s = CalendarNotesText.linked("Call 555-0177 or see https://example.org first", cut: false)
        XCTAssertTrue(s.runs.contains { $0.link?.absoluteString == "https://example.org" })
        XCTAssertTrue(s.runs.contains { $0.link?.scheme == "tel" })
    }
}

final class FourthTesterTests: XCTestCase {
    func testHowOftenLeadsWithTheCommonOnes() {
        XCTAssertEqual(HowOften.allCases.map(\.words), ["Every week", "Every 2 weeks", "Every month", "Every 3 months", "Every 6 months", "Every year"])
    }
}
