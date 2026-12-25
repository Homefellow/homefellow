import XCTest
@testable import Homefellow

// The family screen's rules: resting and night by the clock, where the resting words stand, unticking, goals, the
// list's tidying, saying things one pause at a time, reading the core's chart and lists, and the model's places and
// filter. No clock, no core: times are made, and the model is given a snapshot.

final class ScreenRulesTests: XCTestCase {
    private var cal: Calendar = {
        var c = Calendar(identifier: .gregorian)
        c.timeZone = TimeZone(identifier: "America/Chicago")!
        return c
    }()

    private func at(_ h: Int, _ m: Int = 0, day: Int = 25) -> Date {
        cal.date(from: DateComponents(year: 2026, month: 11, day: day, hour: h, minute: m))!
    }

    func testAwakeWhileTouchedThenRestsAfterFiveMinutes() {
        let t = ScreenTimes()
        XCTAssertEqual(ScreenRules.rest(now: at(8, 4), lastTouch: at(8), times: t, calendar: cal), .awake)
        XCTAssertEqual(ScreenRules.rest(now: at(8, 5), lastTouch: at(8), times: t, calendar: cal), .resting)
    }

    func testNightFromNineToHalfPastSixWrappingMidnight() {
        let t = ScreenTimes()
        XCTAssertFalse(t.isNight(DayMinute(20, 59)))
        XCTAssertTrue(t.isNight(DayMinute(21)))
        XCTAssertTrue(t.isNight(DayMinute(0)))
        XCTAssertTrue(t.isNight(DayMinute(6, 29)))
        XCTAssertFalse(t.isNight(DayMinute(6, 30)))
        XCTAssertEqual(ScreenRules.rest(now: at(23, 48), lastTouch: at(22), times: t, calendar: cal), .night)
    }

    func testTouchedAtNightIsAwakeAndDimmed() {
        let t = ScreenTimes()
        XCTAssertEqual(ScreenRules.rest(now: at(23, 1), lastTouch: at(23), times: t, calendar: cal), .awake)
        XCTAssertTrue(ScreenRules.dimmed(now: at(23, 1), times: t, calendar: cal))
        XCTAssertFalse(ScreenRules.dimmed(now: at(12), times: t, calendar: cal))
    }

    func testNoNightWhenItsTimesAreTheSameOrUnset() {
        var t = ScreenTimes(nightFrom: DayMinute(22), nightTo: DayMinute(22))
        XCTAssertFalse(t.isNight(DayMinute(22)))
        t.nightFrom = nil
        XCTAssertEqual(ScreenRules.rest(now: at(23), lastTouch: at(20), times: t, calendar: cal), .resting)
    }

    func testDaytimeNightAndRestingTimesFromAPhone() {
        let t = ScreenTimes(restsAfter: 60, nightFrom: DayMinute(13), nightTo: DayMinute(14))
        XCTAssertEqual(ScreenRules.rest(now: at(13, 30), lastTouch: at(13, 28), times: t, calendar: cal), .night)
        XCTAssertEqual(ScreenRules.rest(now: at(12, 30), lastTouch: at(12, 28), times: t, calendar: cal), .resting)
    }

    func testLooksAgainAtTheEarliestChangeOnly() {
        let t = ScreenTimes()
        XCTAssertEqual(ScreenRules.nextChange(now: at(8), lastTouch: at(8), times: t, calendar: cal), at(8, 5))
        // Resting already: next is the night.
        XCTAssertEqual(ScreenRules.nextChange(now: at(20, 50), lastTouch: at(8), times: t, calendar: cal), at(21))
        // In the night: next is its end in the morning.
        XCTAssertEqual(ScreenRules.nextChange(now: at(23), lastTouch: at(8), times: t, calendar: cal), at(6, 30, day: 26))
    }

    func testRestingWordsMoveEveryFewMinutesNeverStayingPut() {
        let start = at(9)
        let spots = (0..<6).map { ScreenRules.driftSpot(restingSince: start, now: start.addingTimeInterval(Double($0) * 180), rest: .resting) }
        XCTAssertEqual(spots, [2, 3, 4, 0, 1, 2])
        for (a, b) in zip(spots, spots.dropFirst()) { XCTAssertNotEqual(a, b) }
        XCTAssertEqual(ScreenRules.driftSpot(restingSince: start, now: start.addingTimeInterval(179), rest: .resting), 2)
        // Night starts in the middle and moves more slowly.
        XCTAssertEqual(ScreenRules.driftSpot(restingSince: start, now: start.addingTimeInterval(300), rest: .night), 4)
        XCTAssertEqual(ScreenRules.driftSpot(restingSince: start, now: start.addingTimeInterval(360), rest: .night), 0)
    }
}

final class ScreenChoreAndListTests: XCTestCase {
    func testAMisTapUndoesWithoutAGrownUpForFiveSeconds() {
        let t = Date(timeIntervalSince1970: 0)
        XCTAssertFalse(ChoreRules.untickNeedsCode(tickedHere: t, now: t.addingTimeInterval(4.9)))
        XCTAssertTrue(ChoreRules.untickNeedsCode(tickedHere: t, now: t.addingTimeInterval(5)))
        // Ticked somewhere else (a phone, or before the screen started): always a grown-up.
        XCTAssertTrue(ChoreRules.untickNeedsCode(tickedHere: nil, now: t))
    }

    func testStarsAndGoals() {
        XCTAssertEqual(ChoreRules.stars(earned: 18, used: 20), 0)
        XCTAssertEqual(ChoreRules.stars(earned: 25, used: 20), 5)
        XCTAssertTrue(ChoreRules.reachedNow(before: 18, after: 20, goal: 20))
        XCTAssertFalse(ChoreRules.reachedNow(before: 20, after: 21, goal: 20))
        XCTAssertFalse(ChoreRules.reachedNow(before: 0, after: 3, goal: 0))
    }

    func testTidy() {
        XCTAssertEqual(ScreenListRules.tidy("  peanut butter "), "Peanut butter")
        XCTAssertNil(ScreenListRules.tidy("   "))
    }

    func testEachPauseIsOneThingAndWordsAreNeverSplit() {
        var s = ListenSplitter()
        XCTAssertEqual(s.take(final: ""), [])
        XCTAssertEqual(s.take(final: "Peanut butter."), ["Peanut butter"])
        XCTAssertEqual(s.take(final: "Peanut butter."), [])
        XCTAssertEqual(s.take(final: "Peanut butter. Milk and eggs"), ["Milk and eggs"])
        XCTAssertEqual(s.take(final: "Peanut butter. Butter and eggs."), [], "a revised phrase is not another item")
        XCTAssertEqual(s.take(final: "Peanut butter. Milk and eggs. jam."), ["Jam"])
    }

    @MainActor
    func testTheChartBecomesChoresGoalsAndCounts() {
        let tick = ChoreTick(id: "tk", entry: "e1", at: Moment(Date(timeIntervalSince1970: 0)), by: "eli", screen: "Kitchen", device: nil, stars: 2)
        let day = ChoresDay(on: Day(year: 2026, month: 11, day: 25)!, children: [
            ChildChores(child: "nora", name: "Nora", picture: nil, colour: "blue", stars: 9,
                        chores: [ChoreToday(chore: "c1", title: "Make your bed", icon: "bed", stars: 1, days: 127, done: nil)], left: 1,
                        goal: Goal(reward: "r1", title: "Pancake Saturday", icon: nil, stars: 15, have: 9, reached: false, child: "nora", editRevision: "first-round")),
            ChildChores(child: "eli", name: "Eli", picture: nil, colour: "orange", stars: 18,
                        chores: [ChoreToday(chore: "c2", title: "Read", icon: "book", stars: 2, days: 127, done: tick, editRevision: "read-2")], left: 0, goal: nil),
        ], family: Goal(reward: "r2", title: "A day at the zoo", icon: nil, stars: 60, have: 27, reached: false, child: nil), chores: [])
        var s = ScreenModelTests.snapshot()
        ScreenReading.chores(day, into: &s)
        XCTAssertEqual(s.chores.map(\.id), ["c1|nora", "c2|eli"])
        XCTAssertEqual(s.chores[1].tick, "tk")
        XCTAssertEqual(s.chores[1].entry, "e1")
        XCTAssertEqual(s.chores[1].target, ChartTarget(id: "c2", revision: "read-2"))
        XCTAssertEqual(s.goal(for: "nora")?.target, ChartTarget(id: "r1", revision: "first-round"))
        XCTAssertTrue(s.chores[1].done)
        XCTAssertEqual(s.chores[1].symbol, "book.fill")
        XCTAssertEqual(s.stars, ["nora": 9, "eli": 18])
        XCTAssertEqual(s.goal(for: "nora")?.title, "Pancake Saturday")
        XCTAssertEqual(s.familyGoal?.have, 27)
        // The children in the chart's order, eldest first.
        XCTAssertEqual(s.children.map(\.id), ["nora", "eli"])
    }

    @MainActor
    func testUnclassifiedFamilyStaysOnScreenAndOutOfTheGrownUpPrompt() {
        var lists = HomeLists.empty
        lists.people = [
            EntitySummary(id: "p", name: "Lee", picture: nil, kind: nil, kindLabel: nil),
            EntitySummary(id: "a", name: "Sam", picture: nil, kind: "adult", kindLabel: "Adult"),
            EntitySummary(id: "g", name: "Alex", picture: nil, kind: "adult", kindLabel: "Adult", livesHere: false),
            EntitySummary(id: "c", name: "Eli", picture: nil, kind: "child", kindLabel: "Child"),
        ]
        lists.animals = [EntitySummary(id: "b", name: "Biscuit", picture: nil, kind: "dog", kindLabel: "Dog")]
        var snapshot = ScreenModelTests.snapshot()
        snapshot.people = ScreenReading.family(lists)
        let day = ChoresDay(on: Day(year: 2026, month: 11, day: 25)!, children: [], family: nil, chores: [])
        ScreenReading.chores(day, into: &snapshot)
        XCTAssertEqual(snapshot.people.map(\.id), ["a", "p", "c", "b"])
        XCTAssertEqual(snapshot.grownUps, ["Sam"])
        XCTAssertEqual(snapshot.children.map(\.id), ["c"])
    }

    func testAListSaysWhoAddedEachThing() {
        let l = FamilyList(id: "g", name: "Groceries", icon: nil, groceries: true, made: true,
                           toGet: [ListItem(id: "i1", text: "Milk", ticked: false, added: ItemAdder(person: "jo", screen: nil, at: Moment(.now))),
                                   ListItem(id: "i2", text: "Apples", ticked: false, added: ItemAdder(person: nil, screen: "Kitchen", at: Moment(.now)))],
                           ticked: [], chips: ["Eggs", "Bread"], suggestions: ["Bread"])
        let s = ScreenReading.list(l)
        XCTAssertEqual(s.items.map(\.by), ["jo", nil])
        XCTAssertEqual(s.symbol, "cart")
        XCTAssertEqual(s.often, ["Bread"])
    }

    func testColoursByTheCoresWord() {
        XCTAssertEqual(ScreenColour.named("plum", else: 0), .plum)
        XCTAssertEqual(ScreenColour.named(nil, else: 1), .violet)
        XCTAssertEqual(ScreenColour.named("mauve", else: 10), .teal)
    }
}

@MainActor
final class ScreenModelTests: XCTestCase {
    static func snapshot() -> ScreenSnapshot {
        let people = [
            ScreenPerson(id: "sam", name: "Sam", picture: nil, kind: .grownUp, colour: .teal),
            ScreenPerson(id: "jo", name: "Jo", picture: nil, kind: .grownUp, colour: .violet),
            ScreenPerson(id: "eli", name: "Eli", picture: nil, kind: .child, colour: .orange),
            ScreenPerson(id: "nora", name: "Nora", picture: nil, kind: .child, colour: .blue),
            ScreenPerson(id: "biscuit", name: "Biscuit", picture: nil, kind: .animal, colour: .rose),
        ]
        return ScreenSnapshot(householdName: "The Riveras", people: people, days: [], todos: [ScreenTodo(id: "t1", title: "Take the bins out", line: nil, who: nil)],
                              chores: [], goals: [], lists: [], stars: [:])
    }

    func testLeavingTheScreenReleasesItsContentAndNavigation() {
        let model = ScreenModel()
        model.use(Self.snapshot())
        model.go(.week)
        model.tapFace("eli")
        model.sheet = .day(model.today)
        model.stop()
        XCTAssertFalse(model.loaded)
        XCTAssertTrue(model.snapshot.people.isEmpty)
        XCTAssertEqual(model.place, .today)
        XCTAssertNil(model.sheet)
        XCTAssertNil(model.filter)
        XCTAssertNil(model.toast)
    }

    func testPlacesAndTheFaceFilter() {
        let model = ScreenModel()
        model.use(Self.snapshot())
        model.go(.chores)
        XCTAssertEqual(model.place, .chores)
        model.tapFace("eli")
        XCTAssertEqual(model.filter, "eli")
        XCTAssertEqual(model.toast?.text, "Just Eli. Tap again for everyone.")
        model.tapFace("eli")
        XCTAssertNil(model.filter)
        model.tapFace("nora")
        model.go(.week)
        XCTAssertNil(model.filter, "a new place shows everyone")
    }

    func testATodoAsksWhoDidIt() {
        let model = ScreenModel()
        model.use(Self.snapshot())
        model.tapTodo(model.snapshot.todos[0])
        XCTAssertEqual(model.sheet, .who("t1"))
    }

    func testRestingClosesWhatsOpenAndGoesBackToToday() {
        let model = ScreenModel()
        model.use(Self.snapshot())
        model.times.nightFrom = nil   // whatever the hour the tests run at
        model.go(.lists)
        model.sheet = .day(Day(year: 2026, month: 11, day: 25)!)
        model.restNow()
        XCTAssertEqual(model.rest, .resting)
        XCTAssertNil(model.sheet)
        XCTAssertEqual(model.place, .today)
        model.wake()
        XCTAssertEqual(model.rest, .awake)
    }

    func testNoCodeSetSaysSo() async {
        let model = ScreenModel()
        let answer = await model.enter("1234", for: .give(goal: "g", revision: "initial"))
        XCTAssertEqual(answer, .noCode)
    }

    func testPlacesTheSettingsLeaveOut() {
        let model = ScreenModel()
        var s = Self.snapshot()
        s.showsChores = false
        model.use(s)
        XCTAssertEqual(ScreenPlace.allCases.filter(model.shows), [.today, .week, .month, .lists])
        model.go(.chores)
        XCTAssertEqual(model.place, .today)
        model.go(.lists)
        XCTAssertEqual(model.place, .lists)
    }

    func testWhoWordsAndEveryone() {
        let s = Self.snapshot()
        XCTAssertEqual(ScreenWords.who(["eli", "nora"], in: s), "Eli and Nora")
        XCTAssertEqual(ScreenWords.who(["sam", "jo", "eli", "nora"], in: s), "Everyone")
        XCTAssertEqual(ScreenWords.busy("jo", in: s), "Jo is busy")
        XCTAssertEqual(ScreenWords.busy("", in: s), "Busy")
        XCTAssertEqual(ScreenWords.time(DayMinute(16, 30)), "4:30 pm")
        XCTAssertEqual(ScreenWords.time(DayMinute(0)), "12 am")
    }

    func testDayColumnsKeepTheFamilyOnAQuietDay() {
        let s = Self.snapshot()
        let cols = DayColumns.people([], family: s.people).map(\.id)
        XCTAssertEqual(cols, ["sam", "jo", "eli", "nora"], "grown-ups and children, not the dog with nothing on")
        let groom = ScreenEvent(id: "g", eventId: "g", day: Day(year: 2026, month: 11, day: 25)!, start: DayMinute(10), end: DayMinute(11), title: "Grooming", place: nil,
                                whom: ["biscuit"], busy: nil, isHomefellows: true)
        XCTAssertTrue(DayColumns.people([groom], family: s.people).contains { $0.id == "biscuit" })
        XCTAssertEqual(DayColumns.hours([groom]), 7...21)
    }

    func testPersonalDeviceSkipsPinForGiveReward() async {
        let model = ScreenModel()
        var s = Self.snapshot()
        s.isSharedDevice = false
        let g = ScreenGoal(id: "g1", title: "Movie night", stars: 10, child: "nora", have: 10)
        s.goals = [g]
        model.use(s)
        model.askToGive(g)
        XCTAssertNil(model.sheet, "personal device in family screen layout must not ask for a shared PIN")
    }

    func testSharedDeviceAsksPinForGiveReward() {
        let model = ScreenModel()
        var s = Self.snapshot()
        s.isSharedDevice = true
        let g = ScreenGoal(id: "g1", title: "Movie night", stars: 10, child: "nora", have: 10, editRevision: "first-round")
        s.goals = [g]
        model.use(s)
        model.askToGive(g)
        XCTAssertEqual(model.sheet, .code(.give(goal: "g1", revision: "first-round")))
        var next = g
        next.editRevision = "another-round"
        model.askToGive(next)
        XCTAssertEqual(model.sheet, .code(.give(goal: "g1", revision: "another-round")))
    }

    func testMonthGridMathRespectsWeekStartAndMonthShift() {
        // November 2026 starts on Sunday (Nov 1 = Sun, 30 days).
        let sun = ScreenMonthGrid.days(year: 2026, month: 11, weekStartsMonday: false)
        XCTAssertEqual(sun.count, 35)
        XCTAssertEqual(sun.first, Day(year: 2026, month: 11, day: 1))
        XCTAssertEqual(sun.last, Day(year: 2026, month: 12, day: 5))

        let mon = ScreenMonthGrid.days(year: 2026, month: 11, weekStartsMonday: true)
        XCTAssertEqual(mon.count, 42)
        XCTAssertEqual(mon.first, Day(year: 2026, month: 10, day: 26))
        XCTAssertEqual(ScreenMonthGrid.shift(year: 2026, month: 12, by: 1).year, 2027)
        XCTAssertEqual(ScreenMonthGrid.shift(year: 2026, month: 12, by: 1).month, 1)
        XCTAssertEqual(ScreenMonthGrid.shift(year: 2026, month: 1, by: -1).year, 2025)
        XCTAssertEqual(ScreenMonthGrid.shift(year: 2026, month: 1, by: -1).month, 12)
    }

    func testScreenCalendarUsesExclusiveEndsEvenAtMidnight() throws {
        let day = Day("2026-12-02")!
        var draft = ScreenEventDraft(title: "Camp", day: day, allDay: true, start: DayMinute(23, 51),
                                     end: DayMinute(0, 7), place: " ", whom: ["eli"])
        let allDay = try draft.event(zone: .gmt)
        XCTAssertNil(allDay.place)
        XCTAssertEqual(allDay.starts, .day(day))
        XCTAssertEqual(allDay.ends, .day(day.adding(days: 1)))
        XCTAssertEqual(draft.lastDay(keeping: nil), day)
        draft.allDay = false
        let late = try draft.event(zone: .gmt)
        XCTAssertEqual(late.ends.description, "2026-12-03T00:07")
        XCTAssertEqual(draft.lastDay(keeping: nil), day.adding(days: 1))
        draft.end = draft.start
        XCTAssertEqual(try draft.event(zone: .gmt).ends.description, "2026-12-03T23:51")
    }

    func testSharedDeviceEventPolicyControlsPinPrompt() {
        let model = ScreenModel()
        var s = Self.snapshot()
        s.isSharedDevice = true
        s.eventsEdit = "code"
        model.use(s)
        let draft = ScreenEventDraft(title: "Soccer", day: Day(year: 2026, month: 11, day: 28)!, allDay: false,
                                     start: DayMinute(16, 0), end: DayMinute(17, 0), place: "Park", whom: ["eli"])
        model.saveNewEvent(draft)
        XCTAssertEqual(model.sheet, .code(.addEvent(draft)))

        s.eventsEdit = "anyone"
        model.use(s)
        model.sheet = .addEvent(draft.day)
        model.saveNewEvent(draft)
        XCTAssertNil(model.sheet, "anyone policy must not ask for a PIN when adding")

        s.eventsEdit = "off"
        model.use(s)
        XCTAssertFalse(model.canAddEvents)
    }

    func testWeatherParsersAndWmoCodes() {
        let geo = #"{"results":[{"id":4887398,"name":"Chicago","admin1":"Illinois","country":"United States","latitude":41.8781136,"longitude":-87.6297982}]}"#.data(using: .utf8)!
        let places = WeatherClient.parseGeocode(data: geo)
        XCTAssertEqual(places.count, 1)
        XCTAssertEqual(places[0].label, "Chicago, Illinois")
        XCTAssertEqual(places[0].coarseLat, "41.88")
        XCTAssertEqual(places[0].coarseLon, "-87.63")

        let json = #"{"current":{"temperature_2m":63.7,"weather_code":2,"is_day":1},"hourly":{"time":["2026-11-26T14:00","2026-11-26T15:00","2026-11-26T16:00","2026-11-26T19:00"],"temperature_2m":[65.2,64.1,62.8,56.0],"weather_code":[2,2,61,0],"is_day":[1,1,1,0],"precipitation_probability":[10,15,45,0]},"daily":{"time":["2026-11-26","2026-11-27"],"weather_code":[2,61],"temperature_2m_max":[68.2,55.4],"temperature_2m_min":[48.1,41.9],"precipitation_probability_max":[10,80]}}"#.data(using: .utf8)!
        let forecast = WeatherClient.parseForecast(data: json, place: "Chicago, Illinois", unit: "f", fetchedAt: .now)
        XCTAssertNotNil(forecast)
        XCTAssertEqual(forecast?.currentTemp, 64)
        XCTAssertEqual(forecast?.days.count, 2)
        XCTAssertEqual(forecast?.days[0].high, 68)
        XCTAssertEqual(forecast?.days[1].precipChance, 80)
        XCTAssertEqual(forecast?.hours.count, 4)
        let upcoming = forecast?.upcomingHours(from: Day("2026-11-26")!, hour: 15, limit: 2) ?? []
        XCTAssertEqual(upcoming.map(\.hour), [15, 16])
        XCTAssertEqual(upcoming.last?.precipChance, 45)
        XCTAssertEqual(forecast?.hours.last?.isDay, false)
        XCTAssertEqual(WeatherCodes.describe(code: 61).label, "Rain")
        XCTAssertEqual(WeatherCodes.describe(code: 0, isDay: false).symbol, "moon.stars.fill")
    }

    func testRestingPhotoRulesCycleShuffleAndFormatSummary() {
        let t0 = Date(timeIntervalSince1970: 1_764_200_000)
        XCTAssertNil(RestingPhotoRules.photoIndex(count: 0, restingSince: t0, now: t0, intervalSeconds: 60, seed: 42, shuffle: true))
        XCTAssertEqual(RestingPhotoRules.photoIndex(count: 1, restingSince: t0, now: t0.addingTimeInterval(500), intervalSeconds: 30, seed: 42, shuffle: true), 0)

        // Sequential order advances every intervalSeconds.
        XCTAssertEqual(RestingPhotoRules.photoIndex(count: 3, restingSince: t0, now: t0.addingTimeInterval(0), intervalSeconds: 60, seed: 7, shuffle: false), 0)
        XCTAssertEqual(RestingPhotoRules.photoIndex(count: 3, restingSince: t0, now: t0.addingTimeInterval(65), intervalSeconds: 60, seed: 7, shuffle: false), 1)
        XCTAssertEqual(RestingPhotoRules.photoIndex(count: 3, restingSince: t0, now: t0.addingTimeInterval(185), intervalSeconds: 60, seed: 7, shuffle: false), 0)

        // Shuffle visits every photo once per cycle and avoids repeating the last photo at cycle boundary.
        let c0 = RestingPhotoRules.shuffledOrder(count: 5, seed: 99, cycle: 0)
        let c1 = RestingPhotoRules.shuffledOrder(count: 5, seed: 99, cycle: 1)
        XCTAssertEqual(Set(c0), Set(0..<5))
        XCTAssertEqual(Set(c1), Set(0..<5))
        XCTAssertNotEqual(c0.last, c1.first)

        XCTAssertEqual(RestingPhotoRules.summary(enabled: false, count: 8, intervalSeconds: 60), "Paintings")
        XCTAssertEqual(RestingPhotoRules.summary(enabled: true, count: 0, intervalSeconds: 60), "Paintings")
        XCTAssertEqual(RestingPhotoRules.summary(enabled: true, count: 1, intervalSeconds: 30), "1 photo · Every 30 sec")
        XCTAssertEqual(RestingPhotoRules.summary(enabled: true, count: 12, intervalSeconds: 180), "12 photos · Every 3 min")

        // Shared screen with code asks for the grown-up's code before opening resting photos; personal device opens directly.
        let model = ScreenModel()
        var s = Self.snapshot()
        s.isSharedDevice = true
        s.codeSet = true
        model.use(s)
        model.openRestingPhotos()
        XCTAssertEqual(model.sheet, .code(.managePhotos))

        s.isSharedDevice = false
        model.use(s)
        model.openRestingPhotos()
        XCTAssertEqual(model.sheet, .restingPhotos)
    }
}
