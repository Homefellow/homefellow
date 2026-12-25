import XCTest
@testable import Homefellow

/// Lists', chores' and family screens' own logic: the words, how a phrase said becomes one item, the days a chore
/// comes back, and the Groceries id made as the core makes it.
final class ListsChoresTests: XCTestCase {
    func testRapidTapsShareOneWriterPerItem() {
        var checks = ListChecks()
        XCTAssertTrue(checks.tap("milk", wasTicked: false))
        XCTAssertTrue(checks.tap("bread", wasTicked: false))
        XCTAssertFalse(checks.tap("milk", wasTicked: false))
        XCTAssertEqual(checks.desired("milk"), false)
        XCTAssertEqual(checks.desired("bread"), true)
        XCTAssertFalse(checks.tap("milk", wasTicked: true))
        XCTAssertEqual(checks.desired("milk"), true)
        checks.finish("milk")
        XCTAssertNil(checks.desired("milk"))
        XCTAssertTrue(checks.tap("milk", wasTicked: true))
        XCTAssertEqual(checks.desired("milk"), false)
    }

    func testLongSuggestionStaysOnItsOwnRow() {
        XCTAssertEqual(FlowLayout.rows([65, 70, 72, 256], width: 300, spacing: 8), [0..<3, 3..<4])
    }

    func testGroceriesIdIsTheCoresOwn() {
        // crates/core: made_from("list", ["groceries"]).
        XCTAssertEqual(ListsLook.madeFrom("list", ["groceries"]), "c6c901bd5ee1eba9669a2078d4bf83d7")
    }

    /// "Stars to reach it" asks the core (`choices`, `chores_reward`, `stars`) and keeps an edited reward's odd count.
    func testRewardStarChoicesComeFromTheCore() async throws {
        let runner = CapturingRunner()
        let offered = try await Core(runner: runner).rewardStarChoices()
        let asked = try XCTUnwrap(runner.commands.last)
        XCTAssertEqual(asked["do"] as? String, "choices")
        XCTAssertEqual(asked["table"] as? String, "chores_reward")
        XCTAssertEqual(asked["column"] as? String, "stars")
        XCTAssertEqual(offered, [10, 15, 20, 30, 40, 60])
        XCTAssertEqual(ChoresWords.rewardStarsStart, 15)
        XCTAssertTrue(offered.contains(ChoresWords.rewardStarsStart))
        XCTAssertEqual(ChoresWords.rewardStarChoices(offered: offered, current: 20), offered)
        XCTAssertEqual(ChoresWords.rewardStarChoices(offered: offered, current: 25), [10, 15, 20, 25, 30, 40, 60])
        XCTAssertEqual(ChoresWords.rewardStarChoices(offered: [], current: 15), [15], "before the core answers")
    }

    /// A goal's stars are counted one by one up to twenty, a bar beyond (the guide, as on Android and the Mac).
    func testStarsUpToTwentyThenABar() {
        XCTAssertEqual(StarTrack.countedUpTo, 20)
    }

    func testEachSettledPhraseIsOneThing() {
        XCTAssertEqual(ListListener.newPhrase(final: "peanut butter", taken: ""), "Peanut butter")
        XCTAssertEqual(ListListener.newPhrase(final: "peanut butter dish soap.", taken: "peanut butter"), "Dish soap")
        XCTAssertNil(ListListener.newPhrase(final: "peanut butter", taken: "peanut butter"))
        XCTAssertNil(ListListener.newPhrase(final: "something else", taken: "peanut butter"), "a rewrite isn't a new thing")
    }

    func testHowOftenAChoreComesBack() {
        XCTAssertEqual(ChoresWords.often(127), "Every day")
        XCTAssertEqual(ChoresWords.often(31), "Weekdays")
        XCTAssertEqual(ChoresWords.often(4), "Wednesdays")
        XCTAssertEqual(ChoresWords.often(1 | 4 | 16), "Mon, Wed, Fri")
        // Day.weekday: 1 Sunday … 7 Saturday; the core's bits: Monday 1 … Sunday 64.
        XCTAssertEqual(ChoresWords.bit(weekday: 2), 1)
        XCTAssertEqual(ChoresWords.bit(weekday: 1), 64)
    }

    func testTheWords() {
        XCTAssertEqual(ListsWords.note("Ticked off", "Milk"), "Ticked off milk")
        XCTAssertEqual(ListsWords.toGet(0), "Nothing to get")
        XCTAssertEqual(ChoresWords.stars(1), "a star")
        XCTAssertEqual(ChoresWords.left(0), "All done today")
        let zone = TimeZone(identifier: "America/Chicago")!
        let d = Day(year: 2026, month: 11, day: 25)!.start(in: zone).addingTimeInterval(7 * 3600 + 38 * 60)
        XCTAssertEqual(ChoresWords.time(d, zone: zone), "7:38 am")
        let g = Goal(reward: "r", title: "Movie night", icon: "film", stars: 20, have: 16, reached: false, child: "n")
        XCTAssertEqual(ChoresWords.goal(g), "16 of 20 stars. 4 more to go.")
        XCTAssertEqual(ChoresWords.reached(g, name: "Nora"), "Nora reached movie night")
        XCTAssertEqual(ChoresWords.reached(g, name: nil), "Movie night, together")
        XCTAssertEqual(DeviceScreenWords.minutes(of: DeviceScreenWords.date(21 * 60 + 30)), 21 * 60 + 30)
    }

    func testChoreAndRewardSymbolsMatchBetweenPhoneAndFamilyScreen() {
        XCTAssertEqual(ChoresWords.symbol("blocks"), "puzzlepiece.fill")
        for key in ChoresWords.pictures + ["unknown"] {
            XCTAssertEqual(ChoreSymbols.symbol(key), ChoresWords.symbol(key), "chore icon mismatch for \(key)")
        }
        let chores = ChoresWords.pictures.enumerated().map { idx, key in
            ChoreToday(chore: "c\(idx)", title: key, icon: key, stars: 1, days: 127, done: nil)
        }
        let day = ChoresDay(on: Day(year: 2026, month: 11, day: 25)!, children: [
            ChildChores(child: "nora", name: "Nora", picture: nil, colour: "blue", stars: 0, chores: chores, left: chores.count, goal: nil),
        ], family: nil, chores: [])
        var snapshot = ScreenSnapshot.empty
        ScreenReading.chores(day, into: &snapshot)
        XCTAssertEqual(snapshot.chores.map(\.symbol), ChoresWords.pictures.map(ChoresWords.symbol))

        for key in ChoresWords.rewardPictures + ["unknown"] {
            XCTAssertEqual(ChoreSymbols.rewardSymbol(key), ChoresWords.rewardSymbol(key), "reward icon mismatch for \(key)")
            let goal = Goal(reward: "r-\(key)", title: key, icon: key, stars: 10, have: 0, reached: false, child: nil)
            XCTAssertEqual(ScreenReading.goal(goal).symbol, ChoresWords.rewardSymbol(key))
        }
        let nilGoal = Goal(reward: "r-nil", title: "Gift", icon: nil, stars: 10, have: 0, reached: false, child: nil)
        XCTAssertEqual(ScreenReading.goal(nilGoal).symbol, ChoresWords.rewardSymbol(nil))
    }
}

final class CodeWaitAndBusyTests: XCTestCase {
    func testTheWaitSaysHowLong() {
        XCTAssertEqual(CoreRefusal.waitWords(45), "Too many tries. Try again in 45 seconds.")
        XCTAssertEqual(CoreRefusal.waitWords(120), "Too many tries. Try again in 2 minutes.")
        XCTAssertEqual(CoreRefusal.waitWords(nil), "Too many tries. Try again in a minute.")
        let reply = Data(#"{"ok":false,"error":"code_wait","message":"","detail":{"seconds":59}}"#.utf8)
        XCTAssertThrowsError(try Core.check(reply)) { e in
            XCTAssertEqual((e as? CoreRefusal)?.waitSeconds, 59)
            XCTAssertEqual((e as? CoreRefusal)?.words(for: .saving), "Too many tries. Try again in 59 seconds.")
        }
    }
}

@MainActor
private final class MockSpeechRecogniser: SpeechRecogniser {
    let isAvailable: Bool
    let eventsToSend: [SpeechEvent]
    init(available: Bool = true, events: [SpeechEvent] = []) {
        self.isAvailable = available
        self.eventsToSend = events
    }
    func available() async -> Bool { isAvailable }
    func start(vocabulary: [String]) async throws -> AsyncStream<SpeechEvent> {
        let events = eventsToSend
        return AsyncStream { continuation in
            for e in events { continuation.yield(e) }
            continuation.finish()
        }
    }
    func stop() async {}
    func cancel() async {}
}

@MainActor
final class ListListenerAndModelTests: XCTestCase {
    func testDefaultInitKeepsOfferedTrueUntilAvailabilityChecked() {
        // Default init creates OnDeviceSpeech() so self.recogniser != nil -> offered starts true.
        let listener = ListListener()
        XCTAssertTrue(listener.offered, "default init must check self.recogniser, not the nil parameter")
        let off = ListListener(recogniser: nil, onDevice: false)
        XCTAssertFalse(off.offered, "when onDevice is false and recogniser is nil, offered is false")
    }

    func testMockRecogniserAvailabilityAndFailureSurfacing() async {
        let ok = ListListener(recogniser: MockSpeechRecogniser(available: true))
        try? await Task.sleep(for: .milliseconds(50))
        XCTAssertTrue(ok.offered)

        let no = ListListener(recogniser: MockSpeechRecogniser(available: false))
        try? await Task.sleep(for: .milliseconds(50))
        XCTAssertFalse(no.offered)

        let failing = ListListener(recogniser: MockSpeechRecogniser(available: true, events: [.failed]))
        failing.begin(names: []) { _ in }
        try? await Task.sleep(for: .milliseconds(50))
        XCTAssertNotNil(failing.error, "speech failure should surface an error message")
        XCTAssertFalse(failing.isListening)
    }

    func testListsChoresTodosAndNotesDecodeOptionalPrivateField() throws {
        // ListSummary with and without "private"
        let summaryWith = try CoreJSON.decoder.decode(ListSummary.self, from: Data(#"""
            {"id":"l1","name":"Gifts","icon":"gift","groceries":false,"made":true,"to_get":3,"added_by":["p1"],"private":true}
        """#.utf8))
        XCTAssertEqual(summaryWith.isPrivate, true)
        XCTAssertTrue(summaryWith.isPrivateList)

        let summaryWithout = try CoreJSON.decoder.decode(ListSummary.self, from: Data(#"""
            {"id":"l2","name":"Groceries","icon":"cart","groceries":true,"made":true,"to_get":0,"added_by":[]}
        """#.utf8))
        XCTAssertNil(summaryWithout.isPrivate)
        XCTAssertFalse(summaryWithout.isPrivateList)

        // FamilyList with "private"
        let list = try CoreJSON.decoder.decode(FamilyList.self, from: Data(#"""
            {"id":"l1","name":"Gifts","icon":"gift","groceries":false,"made":true,"to_get":[],"ticked":[],"chips":["Paper","Ribbon"],"suggestions":["Ribbon"],"private":true}
        """#.utf8))
        XCTAssertTrue(list.isPrivateList)
        XCTAssertEqual(list.suggestions, ["Ribbon"])

        // DueTodo with and without "private"
        let duePriv = try CoreJSON.decoder.decode(DueTodo.self, from: Data(#"""
            {"id":"t1","title":"Secret","who":null,"due":null,"target":false,"week_of":null,"shows_from":null,"showing":true,"overdue":false,"done":false,"repeats":false,"last_done":null,"open":true,"stopped":null,"about":[],"private":true}
        """#.utf8))
        XCTAssertTrue(duePriv.isPrivateTodo)

        // TodoSheet with "private"
        let sheet = try CoreJSON.decoder.decode(TodoSheet.self, from: Data(#"""
            {"id":"t1","title":"Secret","note":null,"who":null,"status":"open","shows_before":null,"gone":false,"timing":{"way":"none"},"appointment":null,"about":[],"added_by":null,"due":null,"ticks":[],"private":true}
        """#.utf8))
        XCTAssertTrue(sheet.isPrivateTodo)

        // Note with and without "private"
        let notePriv = try CoreJSON.decoder.decode(Note.self, from: Data(#"""
            {"id":"n1","on":"2026-11-25","text":"Private note","by":"p1","private":true}
        """#.utf8))
        XCTAssertTrue(notePriv.isPrivateNote)

        let noteDefault = try CoreJSON.decoder.decode(Note.self, from: Data(#"""
            {"id":"n2","on":"2026-11-25","text":"Shared note","by":"p1"}
        """#.utf8))
        XCTAssertFalse(noteDefault.isPrivateNote)

        // ChoresDay decodes all chores (including ones not scheduled today)
        let chart = try CoreJSON.decoder.decode(ChoresDay.self, from: Data(#"""
            {"on":"2026-11-25","children":[],"family":null,"chores":[{"id":"c1","title":"Take bins out","icon":"bin","days":4,"stars":2,"for_whom":["k1"]}]}
        """#.utf8))
        XCTAssertEqual(chart.chores.count, 1)
        XCTAssertEqual(chart.chores[0].title, "Take bins out")
        XCTAssertEqual(chart.chores[0].days, 4)
    }

    func testAgendaEventRowRuleColours() {
        let cal = AgendaCalendar(id: "c1", name: "Work", colour: "#7A4FB0",
                                 whose: Whom(entity: "jo", name: "Jo", colour: "violet"),
                                 busyOnly: true,
                                 busyOwner: Whom(entity: "jo", name: "Jo", colour: "violet"))
        let now = Moment(.now)
        let forTwo = AgendaItem(event: "e1", occurrence: nil, startsAt: now, endsAt: now, starts: "2026-11-25T09:00", ends: "2026-11-25T10:00",
                                allDay: false, title: "Dentist", place: nil, calendar: AgendaCalendar(id: "c2", name: "Family", colour: "#3F8A4E", whose: nil, busyOnly: false),
                                forWhom: [Whom(entity: "eli", name: "Eli", colour: "orange"), Whom(entity: "nora", name: "Nora", colour: "blue")],
                                note: nil, kind: nil, status: nil, gone: false, madeBy: nil, repeats: false, moved: false, zoneNotKnown: nil)
        XCTAssertEqual(AgendaEventRow.ruleColours(forTwo).count, 2)

        let busy = AgendaItem(event: "e2", occurrence: nil, startsAt: now, endsAt: now, starts: "2026-11-25T13:00", ends: "2026-11-25T14:00",
                              allDay: false, title: nil, place: nil, calendar: cal, forWhom: [],
                              note: nil, kind: nil, status: nil, gone: false, madeBy: nil, repeats: false, moved: false, zoneNotKnown: nil)
        XCTAssertEqual(AgendaEventRow.ruleColours(busy).count, 1)

        let own = AgendaItem(event: "e3", occurrence: nil, startsAt: now, endsAt: now, starts: "2026-11-25", ends: "2026-11-26",
                             allDay: true, title: "Birthday", place: nil, calendar: nil, forWhom: [],
                             note: nil, kind: "birthday", status: nil, gone: false, madeBy: "person.birthday_event", repeats: true, moved: false, zoneNotKnown: nil)
        XCTAssertEqual(AgendaEventRow.ruleColours(own), [Palette.gold])

        let untagged = AgendaItem(event: "e4", occurrence: nil, startsAt: now, endsAt: now, starts: "2026-11-25T18:00", ends: "2026-11-25T19:00",
                                  allDay: false, title: "Dinner", place: nil, calendar: AgendaCalendar(id: "c2", name: "Family", colour: "#3F8A4E", whose: nil, busyOnly: false),
                                  forWhom: [], note: nil, kind: nil, status: nil, gone: false, madeBy: nil, repeats: false, moved: false, zoneNotKnown: nil)
        XCTAssertEqual(AgendaEventRow.ruleColours(untagged), [Palette.calendar("#3F8A4E")])
        XCTAssertEqual(dayColours([untagged]), AgendaEventRow.ruleColours(untagged))
        XCTAssertEqual(dayColours([forTwo, busy, own]).count, 3)

        let day = Day(year: 2026, month: 11, day: 25)!
        let events = ScreenReading.events([forTwo, busy, own, untagged], days: [day], family: [])[0].events
        XCTAssertEqual(events.count, 4)
        XCTAssertEqual(events.first { $0.eventId == "e1" }?.calendarColour, "#3F8A4E")
        XCTAssertEqual(events.first { $0.eventId == "e4" }?.calendarColour, "#3F8A4E")
        XCTAssertNil(events.first { $0.eventId == "e2" }?.calendarColour)
        XCTAssertNil(events.first { $0.eventId == "e3" }?.calendarColour)
    }
}
