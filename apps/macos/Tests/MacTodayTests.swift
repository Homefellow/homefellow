import XCTest
@testable import Homefellow

// Today and the Calendar on a Mac (Screens/MacTodayView.swift, MacAllTodosView.swift, MacTodoRows.swift,
// MacTodoDetailSheet.swift, MacTodoForm.swift, MacEventViews.swift, MacCalendarView.swift, App/MacTodayShared.swift
// and App/MacReminders.swift): the rules are the iPhone's own (TodayLogic, TodayModel), compiled from apps/ios; these
// hold the places the Mac joins them.

private func day(_ s: String) -> Day { Day(s)! }
private let today = day("2026-11-30")

private func todo(_ id: String, _ title: String, due: Day? = nil, who: RowID? = nil, repeats: Bool = false, done: Bool = false,
                  target: Bool = false, weekOf: Day? = nil, stopped: TodoStopped? = nil) -> DueTodo {
    DueTodo(id: id, title: title, who: who, due: due, target: target, weekOf: weekOf, showsFrom: nil, showing: true, overdue: false,
            done: done, repeats: repeats, lastDone: nil, open: true, stopped: stopped, about: [])
}

private func summary(_ id: String, _ name: String, kind: String? = "adult") -> EntitySummary {
    var e = EntitySummary(id: id, name: name, picture: nil, kind: kind, kindLabel: nil)
    e.entityType = .person
    return e
}

private func device(_ id: String, person: RowID?, removed: Bool = false) -> DeviceInfo {
    DeviceInfo(device: id, thisDevice: false, name: nil, person: person, adult: true, joinedAt: 1, removedAt: removed ? 2 : nil, lastEntryAt: nil)
}

private let chicago = TimeZone(identifier: "America/Chicago")!
private let family = AgendaCalendar(id: "ca1", name: "Family", colour: "#3F8A4E", whose: nil, busyOnly: false)

/// An agenda item as the core gives it: wall times in the household's zone, moments in UTC.
private func event(_ id: String, start: EventStart, end: EventStart, title: String = "Dentist", allDay: Bool = false,
                   forWhom: [Whom] = [], repeats: Bool = false, occurrence: String? = nil) -> AgendaItem {
    func moment(_ e: EventStart) -> Moment {
        switch e {
        case .at(let w): Moment(w.date(in: chicago))
        case .day(let d): Moment(d.start(in: chicago))
        }
    }
    return AgendaItem(event: id, occurrence: occurrence, startsAt: moment(start), endsAt: moment(end), starts: start.description, ends: end.description,
                      allDay: allDay, title: title, place: nil, calendar: family, forWhom: forWhom, note: nil, kind: nil, status: nil, gone: false,
                      madeBy: nil, repeats: repeats, moved: false, zoneNotKnown: nil)
}

private func at(_ d: Day, _ h: Int, _ m: Int = 0) -> EventStart { .at(WallTime(day: d, hour: h, minute: m)!) }

final class MacTodayTests: XCTestCase {

    // MARK: What needs you

    /// The week strip's line and the Calendar's week title: the month, or both ends in full month names.
    func testAWeekAcrossTwoMonthsIsNamedByItsEndsInFull() {
        XCTAssertEqual(TodayWords.weekTitle(first: day("2026-12-06"), last: day("2026-12-12")), "December 2026")
        XCTAssertEqual(TodayWords.weekTitle(first: day("2026-11-29"), last: day("2026-12-05")), "November 29 \u{2013} December 5")
        XCTAssertEqual(TodayWords.weekTitle(first: day("2026-12-27"), last: day("2027-01-02")),
                       "December 27, 2026 \u{2013} January 2, 2027")
    }

    func testWhatNeedsYouShowsAtMostFiveWithThreeUndated() {
        let dated = (1...4).map { todo("d\($0)", "Dated \($0)", due: today) }
        let undated = (1...4).map { todo("u\($0)", "Undated \($0)") }
        let picked = NeedsYou.pick(dated + undated)
        XCTAssertEqual(picked.rows.count, 5)
        XCTAssertEqual(picked.rows.prefix(4).map(\.id), ["d1", "d2", "d3", "d4"], "dated ones first")
        XCTAssertEqual(picked.more, 2, "three undated are wanted, one fits")
        XCTAssertEqual(NeedsYouSplit.linkWords(more: picked.more), "2 more")
        XCTAssertEqual(NeedsYouSplit.linkWords(more: 0), "All to-dos")
    }

    func testAllToDosIsLinkedOnlyWhenThereAreToDos() {
        XCTAssertFalse(NeedsYouSplit.linksAll(allTodos: [], rows: []))
        XCTAssertTrue(NeedsYouSplit.linksAll(allTodos: [todo("a", "Buy stamps")], rows: []))
    }

    func testAChildsMacListsTheirOwnThenEveryones() {
        let mine = todo("a", "Feed Biscuit", who: "nora")
        let anyone = todo("b", "Water plants")
        let split = NeedsYouSplit.split([mine, anyone], child: true, me: "nora")
        XCTAssertEqual(split.mine.map(\.id), ["a"])
        XCTAssertEqual(split.everyones.map(\.id), ["b"])
        XCTAssertEqual(NeedsYouSplit.split([mine, anyone], child: false, me: "nora").mine.count, 2, "a grown-up's Mac has one list")
    }

    // MARK: Offers

    func testOneOfferAtATimeCalendarsThenInvite() {
        let offers = TodayOffers.all(cannotChange: false, access: .full, showsInvitation: false, nothingToConnect: false, inviting: ["Jo"], child: false)
        XCTAssertEqual(offers, [.calendars, .invite])
        XCTAssertEqual(TodayOffers.shown(offers, today: today) { _ in nil }, .calendars)
        XCTAssertEqual(offers[1].words(inviting: ["Jo"]), "Invite Jo")
        XCTAssertEqual(offers[1].words(inviting: ["Jo", "Sam"]), "Invite someone")
    }

    func testRefusedAccessOffersSettingsAndAChildIsNeverOfferedTheInvite() {
        let offers = TodayOffers.all(cannotChange: false, access: .denied, showsInvitation: false, nothingToConnect: false, inviting: ["Jo"], child: true)
        XCTAssertEqual(offers, [.calendarAccess])
        XCTAssertEqual(offers[0].words(inviting: []), "Homefellow can't see your calendars")
        XCTAssertEqual(offers[0].button, "Open Settings")
        XCTAssertEqual(TodayOffers.all(cannotChange: true, access: .denied, showsInvitation: false, nothingToConnect: false, inviting: ["Jo"], child: false), [])
    }

    func testTheAgendasInvitationTakesTheConnectOffersPlace() {
        XCTAssertTrue(TodayOffers.showsInvitation(loaded: true, householdHasCalendars: false, cannotChange: false, access: .notAsked, nothingToConnect: false))
        let offers = TodayOffers.all(cannotChange: false, access: .notAsked, showsInvitation: true, nothingToConnect: false, inviting: [], child: false)
        XCTAssertEqual(offers, [], "never two offers to connect")
    }

    func testNotNowHidesAnOfferForAWeek() {
        let offers: [TodayOffers.Offer] = [.calendars, .invite]
        let until = OfferHiding.until(swipedOn: today)
        XCTAssertEqual(TodayOffers.shown(offers, today: today) { $0 == .calendars ? until : nil }, .invite)
        XCTAssertEqual(TodayOffers.shown(offers, today: today.adding(days: 7)) { $0 == .calendars ? until : nil }, .calendars)
    }

    func testOnlyGrownUpsWithoutADeviceAreInvited() {
        let people = [summary("me", "Sam"), summary("jo", "Jo"), summary("bea", "Bea")]
        let devices = [device("d1", person: "bea"), device("d2", person: "jo", removed: true)]
        XCTAssertEqual(TodayOffers.inviting(grownUps: people, me: "me", devices: devices).map(\.name), ["Jo"])
    }

    // MARK: The agenda and the strip

    func testAnEventOfSeveralDaysIsListedOnceWithUntil() {
        let trip = event("e1", start: .day(day("2026-11-28")), end: .day(day("2026-12-03")), title: "Trip", allDay: true)
        let placed = AgendaPlacing.byDay([trip], from: today)
        XCTAssertEqual(placed.map(\.day), [today], "begun before today: listed today, once")
        XCTAssertEqual(TodayWords.until(trip, on: today), "Until \(TodayWords.longDay(day("2026-12-02")))")
    }

    func testTheStripsDotsAreThePeoplesColours() {
        let withJo = event("e1", start: at(today, 9), end: at(today, 10), forWhom: [Whom(entity: "jo", name: "Jo", colour: "teal")])
        let nobody = event("e2", start: at(today, 11), end: at(today, 12))
        XCTAssertEqual(MacDayColours.keys([withJo, nobody]), ["p:teal", "none"])
    }

    // MARK: New event

    func testNewEventsTimesMoveTogetherInFiveMinuteSteps() {
        XCTAssertEqual(EventClock.steps().count, 24 * 12)
        XCTAssertTrue(EventClock.steps(keeping: (9, 7)).contains(9 * 60 + 7), "an odd time is kept until it's changed")
        let end = EventClock.moveStart(to: (14, 0), start: (9, 0), end: (10, 30))
        XCTAssertEqual(end.hour, 15)
        XCTAssertEqual(end.minute, 30)
        XCTAssertTrue(EventClock.crossesMidnight(start: (22, 0), end: (1, 0)))
        XCTAssertEqual(EventClock.words(9 * 60 + 5), "9:05 am")
    }

    func testANewEventSendsNoZoneAndAnEndBeforeItsStartIsTheNextDay() throws {
        let t = try XCTUnwrap(EventTimes.times(day: today, allDay: false, start: (22, 0), end: (1, 0)))
        XCTAssertEqual(t.ends, .at(WallTime(day: today.adding(days: 1), hour: 1, minute: 0)!))
        let new = NewEvent(title: "Party", starts: t.starts, ends: t.ends, allDay: false, timeZone: nil, repeats: nil, place: nil)
        XCTAssertNil(new.timeZone)
    }

    func testEditingAnEventOfSeveralDaysKeepsItsLength() throws {
        let trip = event("e1", start: .day(day("2026-12-04")), end: .day(day("2026-12-07")), title: "Trip", allDay: true)
        let extra = EventTimes.extraDays(starts: trip.startTime, ends: trip.endTime)
        XCTAssertEqual(extra, 2)
        let t = try XCTUnwrap(EventTimes.times(day: day("2026-12-04"), allDay: true, start: (9, 0), end: (10, 0), extraDays: extra))
        let new = NewEvent(title: "Ski trip", starts: t.starts, ends: t.ends, allDay: true, timeZone: nil, repeats: nil, place: nil)
        let change = EventClock.ownChange(trip, new, repeats: .never)
        XCTAssertNil(change.time, "a new title leaves the time as it is")
        XCTAssertEqual(change.title, .set("Ski trip"))
    }

    func testWhereANewEventGoes() {
        XCTAssertEqual(NewEventWhere.line(editing: false, writesTo: "Family", wanted: "Family"), "Goes on Family.")
        XCTAssertEqual(NewEventWhere.line(editing: false, writesTo: nil, wanted: "Family"), "Stays in Homefellow. This Mac doesn't have Family.")
        XCTAssertEqual(NewEventWhere.line(editing: true, writesTo: nil, wanted: nil), "Kept in Homefellow")
    }

    // MARK: An event's sheet

    func testAnEventsFootSaysWhereItCameFrom() {
        XCTAssertEqual(EventFoot.line(calendarName: "Family", onCalendar: true, sender: "Sam's iPhone", editableHere: false, addedBy: nil),
                       "From the Family calendar. Sam's iPhone keeps it up to date. To change it, use Apple Calendar on Sam's iPhone.")
        XCTAssertEqual(EventFoot.line(calendarName: "Family", onCalendar: true, sender: "This Mac", editableHere: true, addedBy: "Jo"),
                       "From the Family calendar. This Mac keeps it up to date. Added by Jo.")
        XCTAssertEqual(EventFoot.line(calendarName: nil, onCalendar: false, sender: nil, editableHere: false, addedBy: "Jo"), "Kept in Homefellow. Added by Jo.")
        XCTAssertEqual(EventDirections.url("Dr. Lee")?.absoluteString, "https://maps.apple.com/?daddr=Dr.%20Lee")
        XCTAssertFalse(EventKinds.shown, "an event's kind stays hidden in version 1")
    }

    func testCutNotesSayWhereTheRestIs() {
        let text = CalendarNotesText.linked("Call 555 0100 first", cut: true)
        XCTAssertTrue(String(text.characters).hasSuffix("\u{2026}"))
        XCTAssertEqual(CalendarNotesText.rest, "The rest is in Apple Calendar.")
    }

    // MARK: To-dos

    func testNewToDoSaysWhatAddStillNeeds() {
        XCTAssertEqual(TodoForm.missing(title: " ", kind: .none, hasEvent: false, hasTodo: false, every: nil, when: TodoWhen.none), "Give it a title")
        XCTAssertEqual(TodoForm.missing(title: "Groomer", kind: .repeats, hasEvent: false, hasTodo: false, every: nil, when: nil), "Choose how often")
        XCTAssertEqual(TodoForm.missing(title: "Groomer", kind: .repeats, hasEvent: false, hasTodo: false, every: Length(8, .weeks), when: nil),
                       "Say when it was last done, or Not sure")
        XCTAssertEqual(TodoForm.missing(title: "Wrap it", kind: .beforeEvent, hasEvent: false, hasTodo: false, every: nil, when: nil),
                       "Choose something on the calendar")
        XCTAssertNil(TodoForm.missing(title: "Buy stamps", kind: .none, hasEvent: false, hasTodo: false, every: nil, when: TodoWhen.none))
    }

    func testARepeatingToDoAlwaysHasADayAndNeverRepeatsInDays() {
        let lastDone = TodoWhen.repeats(every: Length(8, .weeks)!, lastDone: day("2026-10-03"), firstDue: nil)
        XCTAssertEqual(lastDone.timing.lastDone, day("2026-10-03"))
        XCTAssertTrue(lastDone.hasDay)
        XCTAssertFalse(HowOften.allCases.contains { $0.length.unit == .days }, "the shortest is a week")
        XCTAssertEqual(HowOften.allCases.map(\.words), ["Every week", "Every 2 weeks", "Every month", "Every 3 months", "Every 6 months", "Every year"])
        XCTAssertEqual(TodoForm.beforeChoices.map(TodoForm.beforeWords), ["The same day", "The day before", "2 days before", "A week before"])
        XCTAssertEqual(StartShowing.allCases.map(\.rawValue), ["On the day", "The day before", "A week before", "A month before"])
    }

    func testBeforeAnotherToDoLeavesOutDoneAndStoppedOnes() {
        let list = [todo("a", "Open"), todo("b", "Done", done: true), todo("c", "Stopped", stopped: .eventGone), todo("d", "Itself")]
        XCTAssertEqual(TodoForm.otherTodos(list, except: "d").map(\.id), ["a"])
    }

    func testComingEventsListARepeatingOneOnce() {
        let first = event("w1", start: at(today, 9), end: at(today, 10), title: "Swim", repeats: true)
        let second = event("w1", start: at(today.adding(days: 7), 9), end: at(today.adding(days: 7), 10), title: "Swim", repeats: true, occurrence: "next")
        XCTAssertEqual(TodoForm.comingEvents([first, second], today: today).count, 1)
    }

    func testTheNotesAfterDoneAndSkipNameWhatsNext() {
        let next = todo("g", "Groomer", repeats: true, target: true, weekOf: day("2027-01-25"))
        XCTAssertEqual(TodoWords.doneNote(after: next, repeats: true), "Done. Next: the week of January 25.")
        XCTAssertEqual(TodoWords.doneNote(after: nil, repeats: false), "Done")
        XCTAssertEqual(TodoWords.skippedNote(after: next, every: Length(8, .weeks)), "Skipped. Next: the week of January 25, 8 weeks from today.")
        XCTAssertEqual(StopWords.question("Take Biscuit to the groomer"), "Stop \u{2018}Take Biscuit to the groomer\u{2019}? It won't come back.")
        XCTAssertEqual(RemoveWords.todo("Groomer"), "Remove \u{2018}Groomer\u{2019}? It won't come back.")
    }

    func testALateToDoReadsWasDue() {
        let late = todo("l", "Renew passport", due: day("2026-11-03"))
        XCTAssertEqual(TodoWords.line(late, timing: .on(due: day("2026-11-03")), today: today, name: { _ in nil }), "Was due November 3")
        XCTAssertEqual(TodoWords.line(todo("s", "Groomer", due: day("2026-11-29")), timing: nil, today: today, name: { _ in nil }), "Was due yesterday")
    }

    func testAPagesToDoSaysWhosDoingItAfterADotAsTheIPhoneDoes() {
        let name: (RowID?) -> String? = { $0 == "jo" ? "Jo" : nil }
        let late = todo("l", "Renew the Honda's registration", due: day("2026-11-27"), who: "jo")
        XCTAssertEqual(PageRows.sub(.todo(late), today: today, name: name), "Was due Friday · Jo")
        XCTAssertEqual(PageRows.sub(.todo(todo("b", "Book the vet", due: day("2026-12-08"), who: "jo")), today: today, name: name), "By December 8 · Jo")
        XCTAssertEqual(PageRows.sub(.todo(todo("n", "Groomer", due: day("2026-12-08"))), today: today, name: name), "By December 8")
        XCTAssertEqual(PageRows.sub(.todo(todo("u", "Clean the gutters", who: "jo")), today: today, name: name), "Jo")
        XCTAssertNil(PageRows.sub(.todo(todo("x", "Someday")), today: today, name: name))
    }

    @MainActor
    func testATickedRowHoldsStruckInItsPlaceOnToday() async {
        let holding = MacDoneHolding()
        let a = todo("a", "One"), b = todo("b", "Two")
        TodayModel.shared.struck.insert("a")
        holding.done(a, in: [a, b], key: "needs", keep: true, today: today, reduceMotion: true) {}
        XCTAssertEqual(holding.list([b], key: "needs", today: today).map(\.id), ["a", "b"], "held where it was")
        TodayModel.shared.struck.remove("a")
        XCTAssertEqual(holding.list([b], key: "needs", today: today).map(\.id), ["b"], "Undo lets it go")
    }

    // MARK: Reminders

    @MainActor
    func testRemindersAreAskedOnceAndNotNowWaitsAWeek() {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        XCTAssertTrue(MacRemindersAsk.shouldAsk(status: .notDetermined, notNowUntil: nil, now: now))
        XCTAssertFalse(MacRemindersAsk.shouldAsk(status: .authorized, notNowUntil: nil, now: now))
        let until = MacRemindersAsk.notNowUntil(from: now)
        XCTAssertFalse(MacRemindersAsk.shouldAsk(status: .notDetermined, notNowUntil: until, now: now.addingTimeInterval(6 * 86_400)))
        XCTAssertTrue(MacRemindersAsk.shouldAsk(status: .notDetermined, notNowUntil: until, now: now.addingTimeInterval(8 * 86_400)))
        XCTAssertEqual(MacRemindersAsk.words, "Homefellow can remind you the morning something is due.")
    }

    // MARK: Booking

    func testBookingOffersThatWeeksEventsButNotRepeatingOnes() {
        let monday = day("2026-12-07")
        let one = event("e1", start: at(monday.adding(days: 2), 10), end: at(monday.adding(days: 2), 11), title: "Grooming")
        let weekly = event("e2", start: at(monday.adding(days: 1), 9), end: at(monday.adding(days: 1), 10), title: "Swim", repeats: true)
        let due = todo("g", "Groomer", repeats: true, target: true, weekOf: monday)
        let start = Booking.week(due, today: today, weekStarts: "monday")
        XCTAssertEqual(start, monday)
        let later = monday.adding(days: 7)
        let moved = event("moved", start: at(later, 10), end: at(later, 11), title: "Grooming")
        let items = [one, weekly, moved]
        XCTAssertEqual(Booking.events(items, week: start, today: today).map(\.event), ["e1"])
        let next = Booking.week(due, today: today, weekStarts: "monday", selected: later)
        XCTAssertEqual(Booking.events(items, week: next, today: today).map(\.event), ["moved"])
        XCTAssertEqual(TodayWords.booked(one), "Booked: \(TodayWords.longDay(monday.adding(days: 2))), 10 am")
    }

    // MARK: The recheck's fixes

    func testChooseItBooksTheRepeatingToDoNotTheOneTicked() {
        let book = TodoSheet(id: "book", title: "Book Biscuit's grooming", note: nil, who: nil, status: "open", showsBefore: nil, gone: false,
                             timing: .beforeTodo(todo: "groom", daysBefore: 7), appointment: nil, about: [], addedBy: nil, due: nil, ticks: [])
        XCTAssertEqual(Booking.target(book, repeats: { $0 == "groom" }), "groom", "the repeating one is booked")
        XCTAssertNil(Booking.target(book, repeats: { _ in false }), "before a one-off: nothing to book, so it isn't asked")
    }

    func testSearchTypedOnAllToDosShowsItsResults() {
        XCTAssertEqual(MacTodayBody.of(allTodos: true, query: "groom"), .search)
        XCTAssertEqual(MacTodayBody.of(allTodos: true, query: " "), .allTodos)
        XCTAssertEqual(MacTodayBody.of(allTodos: false, query: ""), .today)
    }

    func testARewardReachedIsToldOnceOnAGrownUpsMac() {
        XCTAssertTrue(RewardsTold.tells(member: true, chores: true, child: false, shared: false, reminders: true))
        XCTAssertFalse(RewardsTold.tells(member: true, chores: true, child: true, shared: false, reminders: true), "never a child's Mac")
        XCTAssertFalse(RewardsTold.tells(member: true, chores: true, child: false, shared: false, reminders: false), "follows Reminders")
    }
}

@MainActor
final class TodayContinuityTests: XCTestCase {
    func testFilterPrecedesTheFiveRowLimitAndFollowsThePerson() {
        let family = (0..<7).map { todo("n\($0)", "For Nora", due: today, who: "nora") }
            + [todo("shared", "Unassigned"), todo("eli", "For Eli", who: "eli")]
        let router = MacRouter()
        router.todayPerson = "eli"
        router.section = .calendar
        router.section = .today
        XCTAssertEqual(router.todayPerson, "eli")
        let shown = NeedsYou.pick(MacTodayFilter.tasks(family, person: router.todayPerson))
        XCTAssertEqual(shown.rows.map(\.id), ["eli"])
        XCTAssertEqual(shown.more, 0)
        XCTAssertEqual(MacTodayFilter.tasks(family, person: nil), family)
    }

    func testAnEventNeedsAnExplicitMatch() {
        let dentist = event("dentist", start: at(today, 9), end: at(today, 10), forWhom: [Whom(entity: "eli", name: "Eli", colour: "teal")])
        let shared = event("shared", start: at(today, 11), end: at(today, 12))
        XCTAssertTrue(MacTodayFilter.includes(dentist, person: "eli"))
        XCTAssertFalse(MacTodayFilter.includes(dentist, person: "nora"))
        XCTAssertFalse(MacTodayFilter.includes(shared, person: "eli"))
    }

    func testChoresFilterNeverFallsBackToAnotherChild() {
        let children = ["eli", "nora"].map {
            ChildChores(child: $0, name: $0, picture: nil, colour: nil, stars: 1, chores: [], left: 0, goal: nil)
        }
        let day = ChoresDay(on: today, children: children, family: nil, chores: [])
        XCTAssertEqual(MacTodayFilter.children(day, person: "eli").map(\.child), ["eli"])
        XCTAssertTrue(MacTodayFilter.children(day, person: "sam").isEmpty)
        XCTAssertEqual(MacTodayFilter.children(day, person: nil), children)
    }
}
