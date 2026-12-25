import Foundation
import XCTest
@testable import Homefellow

// Lists and chores on a Mac (App/MacListsShared.swift, App/MacChoresRules.swift): the iPhone's words, choices and
// rules, and what a child's Mac may do.

private let chicago = TimeZone(identifier: "America/Chicago")!
private func day(_ s: String) -> Day { Day(s)! }

private func list(_ name: String, groceries: Bool = false, icon: String? = nil, isPrivate: Bool = false) -> FamilyList {
    FamilyList(id: "l-\(name)", name: name, icon: icon, groceries: groceries, made: true, toGet: [], ticked: [], chips: [], isPrivate: isPrivate)
}

private func summary(_ id: String) -> ListSummary {
    ListSummary(id: id, name: id, icon: nil, groceries: false, made: true, toGet: 0, addedBy: [], isPrivate: false)
}

private func goal(_ id: String, have: Int, need: Int, child: RowID?) -> Goal {
    Goal(reward: id, title: "Movie night", icon: "film", stars: need, have: have, reached: have >= need, child: child)
}

private func child(_ id: RowID, _ name: String, goal g: Goal? = nil, chores: [ChoreToday] = []) -> ChildChores {
    ChildChores(child: id, name: name, picture: nil, colour: "teal", stars: g?.have ?? 0, chores: chores, left: chores.count, goal: g)
}

private func chart(_ children: [ChildChores], family: Goal? = nil) -> ChoresDay {
    ChoresDay(on: day("2026-11-30"), children: children, family: family, chores: [])
}

final class MacListsChoresTests: XCTestCase {
    // MARK: Lists' words

    func testNotesUseTheThingsOwnWords() {
        XCTAssertEqual(ListsWords.note("Ticked off", "Milk"), "Ticked off milk")
        XCTAssertEqual(ListsWords.note("Added", "Peanut butter"), "Added peanut butter")
        XCTAssertEqual(ListsWords.note("Removed", "Ivy's Floaties"), "Removed Ivy's Floaties")
        XCTAssertEqual(ListsWords.toGet(7), "7 to get")
        XCTAssertEqual(ListsWords.toGet(0), "Nothing to get")
        XCTAssertEqual(ListsWords.tickedOff(3), "3 ticked off")
    }

    func testTheSevenPicturesStartingOnTheList() {
        XCTAssertEqual(ListsWords.icons, ["cart", "basket", "box", "bag", "gift", "home", "list"])
        XCTAssertEqual(ListsWords.symbol("home"), "house.fill")
        XCTAssertEqual(ListsRules.startingIcon(nil, groceries: true), "cart")
        XCTAssertEqual(ListsRules.startingIcon(nil, groceries: false), "list")
        XCTAssertEqual(ListsRules.startingIcon("gift", groceries: false), "gift")
    }

    func testWhoAddedItAndWhen() {
        let today = day("2026-11-30")
        let yesterday = Moment(day("2026-11-29").start(in: chicago).addingTimeInterval(3600 * 10))
        XCTAssertEqual(ListsWords.addedBy(ItemAdder(person: "jo", screen: nil, at: yesterday), name: "Jo", today: today, zone: chicago),
                       "Added by Jo, yesterday")
        let tuesday = Moment(day("2026-11-24").start(in: chicago).addingTimeInterval(3600 * 10))
        XCTAssertEqual(ListsWords.addedBy(ItemAdder(person: nil, screen: "The kitchen screen", at: tuesday), name: nil, today: today, zone: chicago),
                       "Added on the kitchen screen, Tuesday")
        XCTAssertNil(ListsWords.addedBy(nil, name: nil, today: today, zone: chicago))
    }

    // MARK: What a Mac may do with lists

    func testAChildsMacAddsAndTicksWithoutUndoAndMakesNoLists() {
        XCTAssertFalse(ListsRules.grownUp(childsDevice: true, cannotChange: false))
        XCTAssertFalse(ListsRules.grownUp(childsDevice: false, cannotChange: true))
        XCTAssertTrue(ListsRules.grownUp(childsDevice: false, cannotChange: false))
    }

    func testGroceriesIsEditedButNeverKeptOffOrDeleted() {
        XCTAssertFalse(ListsRules.mayKeepOffOrDelete(true))
        XCTAssertTrue(ListsRules.mayKeepOffOrDelete(false))
        XCTAssertTrue(ListsRules.mayEdit(grownUp: true, made: true))
        XCTAssertFalse(ListsRules.mayEdit(grownUp: false, made: true))
        XCTAssertFalse(ListsRules.mayEdit(grownUp: true, made: false))
        XCTAssertEqual(ListsRules.privacyItem(isPrivate: false), "Keep off family screens")
        XCTAssertEqual(ListsRules.privacyItem(isPrivate: true), "Show on family screens")
    }

    func testEditListSendsOnlyWhatChanged() {
        let costco = list("Costco", icon: "box")
        XCTAssertEqual(ListsRules.ListEdit(name: "Costco", icon: "box", isPrivate: false, from: costco),
                       ListsRules.ListEdit(name: " Costco ", icon: "box", isPrivate: false, from: costco))
        let same = ListsRules.ListEdit(name: " Costco ", icon: "box", isPrivate: false, from: costco)
        XCTAssertNil(same.name); XCTAssertNil(same.icon); XCTAssertNil(same.isPrivate)
        let changed = ListsRules.ListEdit(name: "Sam's Club", icon: "bag", isPrivate: true, from: costco)
        XCTAssertEqual(changed.name, "Sam's Club"); XCTAssertEqual(changed.icon, "bag"); XCTAssertEqual(changed.isPrivate, true)
        // Groceries is never made private; its picture starts as the cart.
        let groceries = ListsRules.ListEdit(name: "Groceries", icon: "cart", isPrivate: true, from: list("Groceries", groceries: true))
        XCTAssertNil(groceries.isPrivate); XCTAssertNil(groceries.icon)
    }

    func testAFailedReadKeepsWhatWasShownAndSelectionStaysOrFallsToTheFirst() {
        let shown = [summary("groceries"), summary("costco")]
        XCTAssertEqual(MacListsRules.kept(nil, else: shown), shown)
        XCTAssertEqual(MacListsRules.kept([summary("x")], else: shown), [summary("x")])
        XCTAssertEqual(MacListsRules.selection("costco", in: shown), "costco")
        XCTAssertEqual(MacListsRules.selection("gone", in: shown), "groceries")
        XCTAssertEqual(MacListsRules.selection(nil, in: shown), "groceries")
        XCTAssertEqual(ListAdders.others(["a", "b", "c", "d"], me: nil), ["a", "b", "c"])
        XCTAssertEqual(ListAdders.others(["me", "a", "b", "c"], me: "me"), ["a", "b", "c"], "never your own face")
        XCTAssertTrue(ListAdders.shown("jo", me: "sam"))
        XCTAssertFalse(ListAdders.shown("sam", me: "sam"), "your own thing shows no face")
        XCTAssertFalse(ListAdders.shown(nil, me: "sam"))
    }

    func testEachPauseIsOneThingWithItsCapital() {
        XCTAssertEqual(ListListener.newPhrase(final: "peanut butter", taken: ""), "Peanut butter")
        XCTAssertEqual(ListListener.newPhrase(final: "peanut butter dish soap", taken: "peanut butter"), "Dish soap")
        XCTAssertNil(ListListener.newPhrase(final: "peanut butter", taken: "peanut butter"))
        XCTAssertEqual(MacListsRules.micFailure("Couldn't listen right now. Check microphone access in Settings, or type instead."),
                       "Couldn't listen right now. Check microphone access in System Settings, or type instead.")
    }

    @MainActor
    func testTheListenerAddsEachSettledPhraseAndKnowsTheFamilysNames() async throws {
        let speech = MacScriptedSpeech(["milk", "eggs"])
        let listener = ListListener(recogniser: speech)
        var added: [String] = []
        listener.begin(names: ["Ivy", "Eli"]) { added.append($0) }
        for _ in 0..<100 where added.count < 2 { try await Task.sleep(for: .milliseconds(20)) }
        XCTAssertEqual(speech.startedWith, ["Ivy", "Eli"])
        XCTAssertEqual(added, ["Milk", "Eggs"])
        XCTAssertEqual(listener.line, "Added eggs. Say the next thing.")
        await listener.stop()
        XCTAssertFalse(listener.isListening)
    }

    @MainActor
    func testSeveralDeletedAtOnceComeBackWithOneUndo() async throws {
        let runner = MacRecordingRunner()
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let router = MacRouter()
        let groceries = try await store.read { try await $0.familyList(nil) }
        let items = Array(groceries.toGet.prefix(2))
        XCTAssertEqual(items.map(\.text), ["Milk", "Bananas"])
        let failed = await MacListsActions.remove(items, store: store, router: router)
        XCTAssertNil(failed)
        XCTAssertEqual(runner.sent("remove_list_item").compactMap { $0["item"] as? String }, items.map(\.id))
        let note = try XCTUnwrap(router.toast)
        XCTAssertEqual(note.message, "Removed milk and bananas")
        // One note, one Undo, taking back both removals (newest first).
        XCTAssertEqual(note.undoing.count, 2)
        XCTAssertEqual(Set(note.undoing).count, 2)
        let after = try await store.read { try await $0.familyList(nil) }
        XCTAssertEqual(after.toGet, Array(groceries.toGet.dropFirst(2)))
        for entry in note.undoing { await store.undo(entry) }
        let restored = try await store.read { try await $0.familyList(nil) }
        XCTAssertEqual(restored.toGet, groceries.toGet)
        // One thing alone is the iPhone's note.
        _ = await MacListsActions.remove([items[0]], store: store, router: router)
        XCTAssertEqual(router.toast?.message, "Removed milk")
        XCTAssertEqual(router.toast?.undoing.count, 1)
        XCTAssertEqual(MacListsRules.removedNote(["Milk", "Bananas", "Ivy's Floaties"]), "Removed milk, bananas and Ivy's Floaties")
    }

    // MARK: Chores

    @MainActor
    func testTheChartAndEveryTickAreTheHouseholdsTodayWithNoOtherDay() async throws {
        let runner = MacRecordingRunner()
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let read = await MacChoresActions.chart(store)
        let chart = try XCTUnwrap(read)
        XCTAssertEqual((runner.sent("chores").last?["on"] as? String).flatMap(Day.init), store.today)
        let eli = try XCTUnwrap(chart.children.first)
        let ticked = try await MacChoresActions.tick(try XCTUnwrap(eli.chores.first), for: eli, store: store)
        XCTAssertEqual((runner.sent("tick_chore").last?["on"] as? String).flatMap(Day.init), store.today)
        XCTAssertEqual(runner.sent("tick_chore").last?["child"] as? String, eli.child)
        // A grown-up's Mac: "Ticked for Eli", with Undo.
        XCTAssertFalse(store.isChildsDevice)
        XCTAssertEqual(ticked.note, "Ticked for \(eli.name)")
        XCTAssertNotNil(ticked.undo)
    }

    @MainActor
    func testAChildsOwnTickOnTodaySaysYouGotAStarWithNoUndo() async throws {
        let runner = MacRecordingRunner()
        let probe = HomeStore(runner: PreviewRunner(), preview: true)
        await probe.refresh()
        let probed = await MacChoresActions.chart(probe)
        let eli = try XCTUnwrap(probed?.children.first)
        runner.child = eli.child
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        XCTAssertEqual(store.phase, .member)
        XCTAssertEqual(store.status?.role, "child")
        XCTAssertTrue(store.isChildsDevice)
        XCTAssertEqual(store.me, eli.child)
        // What Your chores on Today shows and ticks.
        let read = await MacChoresActions.chart(store)
        let chart = try XCTUnwrap(read)
        let mine = try XCTUnwrap(MacChoresRules.yourChores(chart, me: store.me))
        let ticked = try await MacChoresActions.tick(try XCTUnwrap(mine.chores.first), for: mine, store: store)
        XCTAssertEqual(ticked.note, "You got a star")
        XCTAssertNil(ticked.undo)
        XCTAssertEqual((runner.sent("tick_chore").last?["on"] as? String).flatMap(Day.init), store.today)
    }

    func testTheChartIsAGrownUpsToSetAndAChildCantTakeAStarBack() {
        XCTAssertFalse(MacChoresRules.grownUp(childsDevice: true, cannotChange: false))
        XCTAssertTrue(MacChoresRules.grownUp(childsDevice: false, cannotChange: false))
        XCTAssertTrue(MacChoresRules.checkEnabled(done: false, canTakeBack: false, readOnly: false))
        XCTAssertFalse(MacChoresRules.checkEnabled(done: true, canTakeBack: false, readOnly: false))
        XCTAssertTrue(MacChoresRules.checkEnabled(done: true, canTakeBack: true, readOnly: false))
        XCTAssertFalse(MacChoresRules.checkEnabled(done: false, canTakeBack: true, readOnly: true))
    }

    func testTheNotesAreTheIPhones() {
        XCTAssertEqual(MacChoresRules.tickNote(stars: 1, childName: "Nora", mine: false), "Ticked for Nora")
        XCTAssertEqual(MacChoresRules.tickNote(stars: 1, childName: "Nora", mine: true), "You got a star")
        XCTAssertEqual(MacChoresRules.tickNote(stars: 2, childName: "Nora", mine: true), "You got 2 stars")
        XCTAssertFalse(MacChoresRules.tickUndo(childsDevice: true))
        XCTAssertEqual(MacChoresRules.tookBack("Nora", stars: 1), "Took back Nora's star")
        XCTAssertEqual(MacChoresRules.tookBack("James", stars: 2), "Took back James' stars")
        XCTAssertEqual(MacChoresRules.addedNote(dueToday: true), "Added. It's on today's chores.")
        XCTAssertEqual(MacChoresRules.addedNote(dueToday: false), "Added to chores.")
        XCTAssertEqual(MacChoresRules.removedChore, "Removed. The stars it earned stay.")
        XCTAssertEqual(ChoresWords.given(goal("r", have: 20, need: 20, child: "n"), name: "Nora"), "Movie night, given. Nora starts again.")
    }

    func testHowOftenOffersEveryDaySomeDaysAndOnceAWeek() {
        XCTAssertEqual(MacChoresRules.Often.allCases.map(\.rawValue), ["Every day", "Some days", "Once a week"])
        XCTAssertEqual(MacChoresRules.mask(.everyDay, days: [0]), 127)
        XCTAssertEqual(MacChoresRules.mask(.someDays, days: MacChoresRules.startingDays), 1 | 4 | 16)
        XCTAssertEqual(MacChoresRules.choose(.onceAWeek, days: [2, 4]), [2])
        XCTAssertEqual(MacChoresRules.choose(.onceAWeek, days: []), [5])
        XCTAssertEqual(MacChoresRules.choose(.someDays, days: []), [0, 2, 4])
        XCTAssertEqual(MacChoresRules.toggle(3, in: [2], often: .onceAWeek), [3])
        XCTAssertEqual(MacChoresRules.toggle(2, in: [2, 4], often: .someDays), [4])
        for (days, often, picked) in [(127, MacChoresRules.Often.everyDay, Set([0, 2, 4])), (4, .onceAWeek, [2]), (21, .someDays, [0, 2, 4])] {
            let opened = MacChoresRules.often(from: days)
            XCTAssertEqual(opened.0, often)
            XCTAssertEqual(opened.1, picked)
        }
        XCTAssertEqual(ChoresWords.often(4), "Wednesdays")
    }

    func testAChoreNeedsANameSomeoneAndADay() {
        XCTAssertFalse(MacChoresRules.choreReady(title: "Feed the pet", who: [], mask: 127))
        XCTAssertFalse(MacChoresRules.choreReady(title: " ", who: ["eli"], mask: 127))
        XCTAssertFalse(MacChoresRules.choreReady(title: "Feed the pet", who: ["eli"], mask: 0))
        XCTAssertTrue(MacChoresRules.choreReady(title: "Feed the pet", who: ["eli"], mask: 1))
        // Monday 2026-11-30 is Monday's bit.
        XCTAssertTrue(MacChoresRules.dueToday(mask: 1, today: day("2026-11-30")))
        XCTAssertFalse(MacChoresRules.dueToday(mask: 2, today: day("2026-11-30")))
    }

    func testStarsAreOneToThreeAndRewardsTheSixChoices() {
        XCTAssertEqual(MacChoresRules.choreStars, [1, 2, 3])
        XCTAssertEqual(MacChoresRules.choreStars(editing: 7), 3)
        XCTAssertEqual(MacChoresRules.rewardStarsStart, 15)
        let offered = [10, 15, 20, 30, 40, 60]
        XCTAssertEqual(MacChoresRules.rewardStarChoices(offered: offered, current: 20), offered)
        XCTAssertEqual(MacChoresRules.rewardStarChoices(offered: offered, current: 25), [10, 15, 20, 25, 30, 40, 60])
        // Before the core has answered, only the count chosen.
        XCTAssertEqual(MacChoresRules.rewardStarChoices(offered: [], current: 15), [15])
        XCTAssertEqual(ChoresWords.common.count, 12)
        XCTAssertEqual(ChoresWords.rewardPictures, ["gift", "film", "treat", "park", "game", "book", "star"])
    }

    /// The reward sheet's star choices come from the core itself (`choices`, `chores_reward`, `stars`), not the app.
    func testRewardStarChoicesAreTheCoresOwn() async throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("hf-stars-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let core = Core(runner: try TempRustRunner(folder: folder))
        let offered = try await core.rewardStarChoices()
        XCTAssertEqual(offered, [10, 15, 20, 30, 40, 60])
        XCTAssertTrue(offered.contains(MacChoresRules.rewardStarsStart), "the default is one the core offers")
        XCTAssertEqual(MacChoresRules.rewardStarChoices(offered: offered, current: 25), [10, 15, 20, 25, 30, 40, 60])
    }

    func testARewardStartsWithNobodyAndSaysWhatItReplaces() {
        XCTAssertFalse(ChoresWords.rewardReady(title: "Movie night", editing: false, together: false, who: nil))
        XCTAssertTrue(ChoresWords.rewardReady(title: "Movie night", editing: false, together: true, who: nil))
        XCTAssertTrue(ChoresWords.rewardReady(title: "Movie night", editing: false, together: false, who: "nora"))
        let nora = child("nora", "Nora", goal: Goal(reward: "r", title: "Ice cream", icon: nil, stars: 10, have: 2, reached: false, child: "nora"))
        XCTAssertEqual(ChoresWords.rewardLine(together: false, who: "nora", children: [nora], family: nil), "It takes the place of ice cream.")
        XCTAssertEqual(ChoresWords.rewardLine(together: true, who: nil, children: [nora], family: nil),
                       "When it's reached, the grown-ups hear. A grown-up marks it given; then the stars start again.")
    }

    func testSavingForSaysWhatsLeftOrReached() {
        XCTAssertEqual(MacChoresRules.goalLine(goal("r", have: 16, need: 20, child: "n"), name: "Nora"), "Nora. 16 of 20 stars. 4 more to go.")
        XCTAssertEqual(MacChoresRules.goalLine(goal("r", have: 20, need: 20, child: nil), name: nil),
                       "Everyone's stars. Reached. A grown-up marks it given.")
        XCTAssertTrue(MacChoresRules.trackIsMarks(20))
        XCTAssertFalse(MacChoresRules.trackIsMarks(30))
        let c = chart([child("eli", "Eli", goal: goal("a", have: 1, need: 10, child: "eli")), child("nora", "Nora")],
                      family: goal("f", have: 3, need: 40, child: nil))
        XCTAssertEqual(MacChoresRules.goals(c).map(\.0.reward), ["a", "f"])
        let chore = Chore(id: "c", title: "Make your bed", icon: "bed", days: 127, stars: 1, forWhom: ["eli", "nora"])
        XCTAssertEqual(MacChoresRules.allChoresLine(chore, children: c.children), "Every day · Eli, Nora")
    }

    func testAChildsOwnBlockIsLeftOutWithNothingToShow() {
        let nothing = chart([child("eli", "Eli")])
        XCTAssertNil(MacChoresRules.yourChores(nothing, me: "eli"))
        XCTAssertNil(MacChoresRules.yourChores(nothing, me: nil))
        let saving = chart([child("eli", "Eli")], family: goal("f", have: 1, need: 40, child: nil))
        XCTAssertEqual(MacChoresRules.yourChores(saving, me: "eli")?.child, "eli")
        XCTAssertEqual(MacChoresRules.familyGoalLine(goal("f", have: 1, need: 40, child: nil)), "Movie night, together: 1 of 40 stars. 39 more to go.")
    }

    func testATickThatReachesBothPlaysTheChildsThenTheFamilys() {
        let before = chart([child("eli", "Eli", goal: goal("a", have: 9, need: 10, child: "eli"))], family: goal("f", have: 39, need: 40, child: nil))
        let after = chart([child("eli", "Eli", goal: goal("a", have: 10, need: 10, child: "eli"))], family: goal("f", have: 40, need: 40, child: nil))
        let played = ChoresWords.newlyReached(before: before, after: after, child: "eli")
        XCTAssertEqual(played.map(\.0.reward), ["a", "f"])
        XCTAssertEqual(played.first?.1, "Eli")
        XCTAssertTrue(ChoresWords.newlyReached(before: after, after: after, child: "eli").isEmpty)
    }
}

/// Says the words it's given, one at a time, each a guess first and then settled (the iPhone's ScriptedSpeech).
@MainActor
final class MacScriptedSpeech: SpeechRecogniser {
    let words: [String]
    private(set) var startedWith: [String]?
    private var feeding: Task<Void, Never>?

    init(_ words: [String]) { self.words = words }

    func available() async -> Bool { true }

    func start(vocabulary: [String]) async throws -> AsyncStream<SpeechEvent> {
        startedWith = vocabulary
        let (stream, continuation) = AsyncStream<SpeechEvent>.makeStream()
        let words = words
        feeding = Task {
            continuation.yield(.words(final: "", guess: ""))
            for i in words.indices {
                try? await Task.sleep(for: .milliseconds(10))
                continuation.yield(.words(final: words[..<i].joined(separator: " "), guess: words[i]))
                continuation.yield(.words(final: words[...i].joined(separator: " "), guess: ""))
            }
        }
        return stream
    }

    func stop() async { feeding?.cancel() }
    func cancel() async { feeding?.cancel() }
}

/// The preview's Riveras, recording every command sent; with `child` set, this Mac is that child's own.
final class MacRecordingRunner: CoreRunner, @unchecked Sendable {
    private let inner = PreviewRunner()
    private let lock = NSLock()
    private var commands: [[String: Any]] = []
    var child: RowID?
    var folder: URL? { nil }

    func run(_ json: Data) async -> Data {
        let fields = (try? JSONSerialization.jsonObject(with: json) as? [String: Any]) ?? [:]
        lock.withLock { commands.append(fields) }
        let out = await inner.run(json)
        guard fields["do"] as? String == "status", let child,
              var reply = try? JSONSerialization.jsonObject(with: out) as? [String: Any] else { return out }
        reply["role"] = "child"
        reply["adult"] = false
        reply["person"] = child
        return (try? JSONSerialization.data(withJSONObject: reply)) ?? out
    }

    func sent(_ name: String) -> [[String: Any]] { lock.withLock { commands.filter { $0["do"] as? String == name } } }
}
