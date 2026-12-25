import Foundation
import XCTest
@testable import Homefellow

// Ask on a Mac (App/MacAskShared.swift, Screens/MacAskChat.swift, the iPhone's AskSession and AskWording compiled
// here): the trail's chips and their words, the chats' groups, search and times, the chat's rules, the Mac's one
// Download, the mic's state and the words, checked without a model or a microphone.

/// A recogniser that says what it's given, for the mic's state.
@MainActor
private final class ScriptedRecogniser: SpeechRecogniser {
    let words: [String]
    var stopped = false
    var cancelled = false
    init(_ words: [String]) { self.words = words }
    func available() async -> Bool { true }
    func start(vocabulary: [String]) async throws -> AsyncStream<SpeechEvent> {
        AsyncStream { c in
            c.yield(.words(final: "", guess: ""))
            c.yield(.words(final: words.joined(separator: " "), guess: "and"))
            c.finish()
        }
    }
    func stop() async { stopped = true }
    func cancel() async { cancelled = true }
}

/// Refuses every question as too long, as the core does past its limit; the preview answers the rest.
private final class TooLongRunner: CoreRunner, @unchecked Sendable {
    var folder: URL? { nil }
    private let inner = PreviewRunner()
    func run(_ json: Data) async -> Data {
        let name = (try? JSONSerialization.jsonObject(with: json) as? [String: Any])?["do"] as? String ?? ""
        if name == "ask" { return Data(#"{"ok":false,"error":"ask_question_too_long","message":"the question is too long"}"#.utf8) }
        return await inner.run(json)
    }
}

@MainActor
final class MacAskTests: XCTestCase {
    private let today = Day("2026-11-24")!

    private func looked(_ lookup: String, asked: String? = nil, entity: String? = nil, name: String? = nil, from: String? = nil, to: String? = nil,
                        found: Bool = true, matched: String? = nil, args: String? = nil, ms: Int? = nil, rows: Int? = nil) -> LookedUp {
        LookedUp(lookup: lookup, asked: asked, matched: matched, entity: entity, name: name, from: from.flatMap(Day.init), to: to.flatMap(Day.init),
                 found: found, args: args, ms: ms, rows: rows)
    }

    private func line(_ id: String, _ speaker: Speaker, _ text: String, ending: Ending? = nil, looked: [LookedUp] = []) -> ChatLine {
        ChatLine(id: id, speaker: speaker, text: text, at: "2026-11-24T18:00:00Z", lookedUp: looked, ending: ending)
    }

    // MARK: The trail

    func testChipsRunThenSettleAndFoundNothingStaysQuiet() {
        let biscuit = looked("entity_page", asked: "Biscuit", entity: "b", name: "Biscuit")
        let weekend = looked("whats_on", asked: "this weekend", from: "2026-11-28", to: "2026-11-29")
        let none = looked("search", asked: "flu jab", found: false)
        let running = AskTrail.chips(done: [], running: [biscuit, weekend], showNothing: true, today: today)
        XCTAssertEqual(running.map(\.state), [.running, .running])
        XCTAssertEqual(running.map(\.words), ["Biscuit", "This weekend"])
        XCTAssertFalse(running.contains { $0.opens })
        let done = AskTrail.chips(done: [biscuit, weekend, none], showNothing: true, today: today)
        XCTAssertEqual(done.map(\.state), [.found, .found, .nothing])
        XCTAssertEqual(done.map(\.words), ["Biscuit", "This weekend", "Nothing about \u{201C}flu jab\u{201D}"])
        XCTAssertEqual(done.map(\.opens), [true, true, false])
        XCTAssertEqual(done.map(\.glyph), [.face("b", "Biscuit"), .days, .search])
        XCTAssertEqual(AskTrail.chips(done: [biscuit, weekend, none], showNothing: false, today: today).count, 2)
        XCTAssertEqual(AskTrail.label(working: true), "Looking")
        XCTAssertEqual(AskTrail.label(working: false), "Looked at")
    }

    func testChipWordsSymbolsAndWhatTheyOpen() {
        XCTAssertEqual(AskTrail.nothingWords(looked("whats_on", asked: "sunday", from: "2026-11-29", to: "2026-11-29", found: false), today: today), "Nothing on Sunday")
        XCTAssertEqual(AskTrail.nothingWords(looked("todos", asked: "Ivy", name: "Ivy", found: false), today: today), "No to-dos about Ivy")
        XCTAssertEqual(AskTrail.foundWords(looked("todos", asked: "Biscuit", entity: "b", name: "Biscuit"), today: today), "To-dos about Biscuit")
        XCTAssertEqual(AskTrail.glyph(looked("todos")), .todos)
        XCTAssertEqual(AskTrail.glyph(looked("last_done", asked: "groomed")), .lastDone)
        // To-dos with no one named open the to-dos; a search never opens anything.
        let todos = AskTrail.chips(done: [looked("todos")], showNothing: true, today: today)
        XCTAssertTrue(todos[0].opens)
        let router = MacRouter()
        MacAskChat.open(looked("todos"), router: router)
        XCTAssertEqual(router.section, .today)
        XCTAssertTrue(router.todayAllTodos)
        // Days open the first day read, in the Calendar's day.
        MacAskChat.open(looked("whats_on", asked: "this weekend", from: "2026-11-28", to: "2026-11-29"), router: router)
        XCTAssertEqual(router.section, .calendar)
        XCTAssertEqual(router.calendarDay, Day("2026-11-28"))
        MacAskChat.open(looked("entity_page", entity: "b", name: "Biscuit"), router: router)
        XCTAssertEqual(router.section, .home)
        XCTAssertEqual(router.selectedEntityID, "b")
    }

    func testRepeatsFoldIntoOneChipAndPastFiveTheTrailFolds() {
        let page = looked("entity_page", asked: "Biscuit", entity: "b", name: "Biscuit")
        let again = looked("entity_page", asked: "the dog", entity: "b", name: "Biscuit")
        XCTAssertEqual(AskTrail.chips(done: [page, again], showNothing: true, today: today).count, 1)
        let many = (0..<7).map { looked("entity_page", asked: "N\($0)", entity: "e\($0)", name: "N\($0)") }
        let folded = AskTrail.folded(AskTrail.chips(done: many, showNothing: true, today: today), unfolded: false)
        XCTAssertEqual(folded.shown.count, 4)
        XCTAssertEqual(folded.more, 3)
        XCTAssertEqual(AskTrail.folded(AskTrail.chips(done: many, showNothing: true, today: today), unfolded: true).more, 0)
    }

    func testShowingAsksWorkingAddsTheLookupAndCopyTheWorkings() {
        let l = looked("entity_page", asked: "Biscuit", entity: "b", name: "Biscuit", args: "{\"name\":\"Biscuit\"}", ms: 12, rows: 3)
        XCTAssertEqual(AskTrail.debugLines(l), ["entity_page {\"name\":\"Biscuit\"}", "12 ms, 3 rows"])
        let answer = ChatLine(id: "a", speaker: .homefellow, text: "October 3.", at: "", lookedUp: [l], ending: .answered, timings: "think 3.4s")
        let w = AskTrail.workings(question: "When was Biscuit last groomed?", line: answer, model: "Homefellow Ask 0.8B")
        XCTAssertTrue(w.hasPrefix("Question: When was Biscuit last groomed?\nModel: Homefellow Ask 0.8B\nLookup: entity_page"))
        XCTAssertTrue(w.contains("Answer: October 3.\nEnded: answered\nTimings: think 3.4s"))
    }

    // MARK: The chat

    func testAnAnswerWithNoWordsSaysHowItEndedAndOffersTryAgain() {
        XCTAssertEqual(AskChatRules.answerText(line("a", .homefellow, "", ending: .answered)), "I couldn't find that in your home.")
        XCTAssertEqual(AskChatRules.answerText(line("a", .homefellow, "  ", ending: .stopped)), "Stopped.")
        XCTAssertEqual(AskChatRules.answerText(line("a", .homefellow, "", ending: .timedOut)), "That took too long. Try again, or ask something smaller.")
        XCTAssertEqual(AskChatRules.answerText(line("a", .homefellow, "* eggs\n- milk")), "• eggs\n• milk")
        XCTAssertTrue(AskChatRules.failedWords(line("a", .homefellow, "", ending: .gaveUp)))
        XCTAssertFalse(AskChatRules.failedWords(line("a", .homefellow, "", ending: .stopped)))
        XCTAssertTrue(AskChatRules.retried(.timedOut) && AskChatRules.retried(.cutOff) && AskChatRules.retried(.gaveUp))
        XCTAssertFalse(AskChatRules.retried(.answered) || AskChatRules.retried(.stopped))
    }

    func testFailuresSayWhatHappenedOnThisMacWithTheRightButtons() {
        XCTAssertEqual(AskWording.failure(.modelBroken, onDevice: true), "The small model on this Mac couldn't start.")
        XCTAssertEqual(AskWording.failure(.tooSlow, onDevice: true), "The small model on this Mac took too long. Try again.")
        XCTAssertEqual(AskWording.failure(.tooSlow, onDevice: false), "The computer Ask uses didn't answer in time. Check it's on and try again.")
        XCTAssertEqual(AskWording.failure(.modelFailed, onDevice: false), "The computer Ask uses didn't answer. Check its address and model in Settings.")
        XCTAssertNil(AskWording.failure(.noModel, onDevice: false))
        XCTAssertTrue(AskChatRules.offersRedownload(.modelBroken, onDevice: true, downloadAvailable: true))
        XCTAssertFalse(AskChatRules.offersRedownload(.modelBroken, onDevice: false, downloadAvailable: true))
        XCTAssertTrue(AskChatRules.offersAskUses(.badAddress, onDevice: false))
        XCTAssertTrue(AskChatRules.offersAskUses(.unreachable, onDevice: false))
        XCTAssertFalse(AskChatRules.offersAskUses(.tooSlow, onDevice: true), "a slow model on this Mac isn't the address's fault")
    }

    /// A question past the core's limit (`ask_question_too_long`) shows the iPhone's sentence in the chat.
    func testRejectedQuestionStaysWithItsSession() async {
        let store = HomeStore(runner: TooLongRunner(), preview: true)
        let session = AskSession()
        await session.load(store)
        let question = session.draft(store)
        question.text = "What time is practice?"
        session.submit(store, about: nil)
        for _ in 0..<100 where question.submitting { try? await Task.sleep(for: .milliseconds(10)) }
        XCTAssertEqual(session.failure, .questionTooLong)
        XCTAssertEqual(session.draft(store).text, question.text)
        XCTAssertEqual(question.text, "What time is practice?")
        XCTAssertTrue(AskSession().draft(store).text.isEmpty)
    }

    func testAQuestionTooLongSaysSoInTheChat() async {
        let store = HomeStore(runner: TooLongRunner(), preview: true)
        let session = AskSession()
        await session.load(store)
        await session.send(String(repeating: "When was Biscuit last groomed? ", count: 200), store)
        XCTAssertEqual(session.failure, .questionTooLong)
        XCTAssertFalse(session.working || session.waitingForModel || session.closedMidAnswer || session.pausedInBackground,
                       "nothing shown ahead of the failure line")
        let words = session.failure.flatMap { AskWording.failure($0, onDevice: true) }
        XCTAssertEqual(words, "That question is too long. Try a shorter one.")
        XCTAssertEqual(AskWording.failure(.questionTooLong, onDevice: false), words)
        XCTAssertFalse(AskChatRules.offersRedownload(.questionTooLong, onDevice: true, downloadAvailable: true))
        XCTAssertFalse(AskChatRules.offersAskUses(.questionTooLong, onDevice: false))
    }

    func testTheLatestThreeAnswersStayWhole() {
        let lines = (1...5).flatMap { [line("q\($0)", .person, "Q"), line("a\($0)", .homefellow, "A")] }
        XCTAssertEqual(AskChatRules.wholeAnswers(lines), ["a3", "a4", "a5"])
    }

    func testAQuestionAboutAPageSaysWhatItsAbout() {
        XCTAssertEqual(AskAbout.question("when was he groomed?", about: "Biscuit"), "About Biscuit: when was he groomed?")
        XCTAssertEqual(AskAbout.question("what's on?", about: nil), "what's on?")
        XCTAssertEqual(MacAskAboutWords.stage(.thinking(tokens: 3)), "Thinking it over…")
    }

    func testTheEmptyChatsQuestionsFollowTheIPhone() {
        XCTAssertEqual(AskWording.suggestions(animals: ["Ross"], hasVet: true), ["What's on this weekend?", "What needs doing this week?", "Who's Ross' vet?"])
        XCTAssertEqual(AskWording.suggestions(animals: ["Biscuit"], hasVet: false)[2], "When was Biscuit last groomed?")
        XCTAssertEqual(AskWording.suggestions(animals: [], hasVet: false), ["What's on this weekend?", "What's on tomorrow?", "What needs doing this week?"])
    }

    func testTheWorkingLineFollowsTheIPhone() {
        XCTAssertEqual(AskWording.working(.loading, running: [], lookedUp: [], first: true, today: today), "Waking up. The first answer takes a little longer.")
        XCTAssertEqual(AskWording.working(.writing(tokens: 3), running: [], lookedUp: [], today: today), "Working out where to look…")
        XCTAssertEqual(AskWording.working(.reading(done: 1, total: 2), running: [], lookedUp: [looked("todos")], today: today), "Reading what it found…")
        XCTAssertEqual(AskWording.working(nil, running: [looked("entity_page", asked: "Biscuit", name: "Biscuit")], lookedUp: [], today: today), "Looking at Biscuit's page…")
        XCTAssertEqual(AskWording.stillWorking, "Still working. Small models take their time.")
    }

    func testAQuestionWithNoModelIsKept() {
        XCTAssertFalse(AskSession.answersNow(model: nil))
        XCTAssertTrue(AskSession.answersNow(model: .onDevice(file: "m.gguf")))
        XCTAssertEqual(AskWording.kept, "I'll answer as soon as I'm ready.")
    }

    // MARK: The chats

    func testChatsAreGroupedSearchedAndTimed() {
        let zone = TimeZone(identifier: "America/Chicago")!
        func chat(_ id: String, _ title: String, _ at: String, questions: [String]? = nil) -> ChatSummary {
            ChatSummary(id: id, title: title, startedAt: at, lastAt: at, questions: questions)
        }
        let chats = [chat("1", "Grooming", "2026-11-24T15:00:00Z"), chat("2", "Vet", "2026-11-23T15:00:00Z"),
                     chat("3", "Weekend", "2026-11-20T15:00:00Z"), chat("4", "Car", "2026-10-01T15:00:00Z", questions: ["When's the Café booked?"])]
        let groups = AskDrawerList.groups(chats, today: today, zone: zone)
        XCTAssertEqual(groups.map(\.name), ["Today", "Yesterday", "Earlier this week", "Earlier"])
        XCTAssertEqual(AskDrawerList.groups([chats[0]], today: today, zone: zone).map(\.name), ["Today"], "empty groups are left out")
        XCTAssertEqual(AskDrawerList.matching(chats, "GROOM").map(\.id), ["1"])
        XCTAssertEqual(AskDrawerList.matching(chats, "cafe").map(\.id), ["4"], "accents and case don't matter, and questions are searched")
        XCTAssertEqual(AskDrawerList.when("2026-11-20T15:00:00Z", today: today, zone: zone), "Friday")
        XCTAssertEqual(AskDrawerList.when("2026-10-01T15:00:00Z", today: today, zone: zone), "October 1")
        XCTAssertNil(AskDrawerList.emptyLine(all: [], shown: 0, search: ""), "with no chats the column says it in its middle, not a line in the list")
        XCTAssertEqual(AskDrawerList.noChats, "No chats yet.")
        XCTAssertEqual(AskDrawerList.emptyLine(all: chats, shown: 0, search: "biscuit"), "No chats about \u{201C}biscuit\u{201D}.")
        XCTAssertNil(AskDrawerList.emptyLine(all: chats, shown: 4, search: ""))
    }

    func testTheChatsFootSaysWhereAskRuns() {
        XCTAssertEqual(AskChatRules.placeName(hub: false, model: nil), "on this Mac")
        XCTAssertEqual(AskChatRules.placeName(hub: false, model: .address(url: "http://192.0.2.20:8080/v1", model: "qwen3:8b")), "on a computer at home")
        XCTAssertEqual(AskChatRules.placeName(hub: true, model: nil), "through your home hub")
    }

    // MARK: Getting ready

    func testALargeModelWaitsForOneDownloadAndASmallOneComesByItself() {
        let big = SmallModel.all.first { $0.bytes > AskReady.autoDownloadLimitBytes }
        let small = SmallModel.lookups
        if let big {
            XCTAssertTrue(MacAskReady.needsClick(keep: false, model: big))
            XCTAssertFalse(MacAskReady.needsClick(keep: true, model: big))
            XCTAssertEqual(MacAskReady.offer(big), "Run Ask privately on this Mac. Download once, \(big.sizeWords).")
            XCTAssertNotNil(MacAskSettings.waitsForDownload(model: big))
        }
        XCTAssertFalse(MacAskReady.needsClick(keep: false, model: small), "a small model says Ask is off, as the phones do")
        XCTAssertNil(MacAskSettings.waitsForDownload(model: small))
        XCTAssertEqual(AskWording.readiness(state: .notStarted, wait: nil, keep: false), "Ask is off on this Mac. Turn on Keep Ask ready in Ask uses.")
        XCTAssertEqual(AskWording.readiness(state: .downloading(done: 310_000_000, total: 530_000_000), wait: .working, keep: true), "Getting Ask ready… 310 of 530 MB")
        XCTAssertEqual(AskWording.readiness(state: .downloading(done: 2_400_000_000, total: 5_700_000_000), wait: .working, keep: true), "Getting Ask ready… 2.4 of 5.7 GB")
        XCTAssertEqual(AskWording.readiness(state: .notStarted, wait: .forWiFi, keep: true), "Waiting for Wi-Fi to get Ask ready")
    }

    func testTheModelIsLoadedAheadOnlyWhenThereIsRoom() {
        let m = SmallModel.lookups
        let onDevice = AskModelChoice.onDevice(file: m.file)
        XCTAssertTrue(MacAskMemory.shouldWarm(model: onDevice, hub: false, state: .ready, enoughRoom: true))
        XCTAssertFalse(MacAskMemory.shouldWarm(model: onDevice, hub: false, state: .ready, enoughRoom: false))
        XCTAssertFalse(MacAskMemory.shouldWarm(model: onDevice, hub: false, state: .downloading(done: 1, total: 2), enoughRoom: true))
        XCTAssertFalse(MacAskMemory.shouldWarm(model: nil, hub: false, state: .ready, enoughRoom: true))
        XCTAssertFalse(MacAskMemory.shouldWarm(model: onDevice, hub: true, state: .ready, enoughRoom: true))
        XCTAssertTrue(MacAskMemory.shouldWarm(model: .address(url: "http://x/v1", model: "q"), hub: false, state: .downloading(done: 1, total: 2), enoughRoom: false) == false)
        XCTAssertTrue(MacAskMemory.enoughMemory(for: m, available: 0))
        XCTAssertFalse(MacAskMemory.enoughMemory(for: m, available: UInt64(m.bytes)))
        XCTAssertTrue(MacAskMemory.enoughMemory(for: m, available: UInt64(m.bytes) * 4 + 2_000_000_000))
    }

    func testAsksLogLinesAreCountsAndShortWords() {
        let n = AskLog.now()
        XCTAssertEqual(Set(n.keys), ["phone", "memory_total", "memory_available", "footprint", "low_power", "thermal", "os"])
        XCTAssertFalse(AskLog.machine.isEmpty)
    }

    // MARK: Asking out loud

    func testStopPutsTheWordsAfterWhatWasTypedAndCancelKeepsNothing() async throws {
        let r = ScriptedRecogniser(["when", "is", "biscuit's", "vet"])
        let d = AskDictation(recogniser: r)
        await d.check()
        XCTAssertTrue(d.offered)
        d.begin(vocabulary: ["Biscuit"])
        try await Task.sleep(for: .milliseconds(100))
        XCTAssertTrue(d.isListening)
        let words = await d.stop()
        XCTAssertEqual(words, "When is biscuit's vet and")
        XCTAssertTrue(r.stopped)
        XCTAssertEqual(AskDictation.appended(words, to: "Hi"), "Hi When is biscuit's vet and")
        XCTAssertEqual(AskDictation.appended("", to: "Hi"), "Hi")
        d.begin(vocabulary: [])
        await d.cancel()
        XCTAssertTrue(r.cancelled)
        XCTAssertEqual(d.state, .idle)
        XCTAssertFalse(AskDictation(recogniser: nil).offered, "no speech on this Mac alone: no mic")
    }

    // MARK: A change in the Settings window

    func testRemoveDownloadForgetsAnyModelOnThisMacReadFresh() {
        XCTAssertTrue(AskModelFiles.forgetsOnRemove(current: .onDevice(file: "m.gguf", thinking: .short), file: "m.gguf"))
        XCTAssertFalse(AskModelFiles.forgetsOnRemove(current: .address(url: "http://192.0.2.20:8080/v1", model: "qwen3:8b"), file: "m.gguf"))
        XCTAssertFalse(AskModelFiles.forgetsOnRemove(current: nil, file: "m.gguf"))
        XCTAssertFalse(AskModelFiles.forgetsOnRemove(current: .onDevice(file: "active.gguf", thinking: nil), file: "m.gguf"))
    }

    func testEveryChangeInSettingsIsHeardByTheOpenChat() async {
        let heard = expectation(description: "the Ask place hears the change")
        let token = NotificationCenter.default.addObserver(forName: .askModelChanged, object: nil, queue: .main) { _ in heard.fulfill() }
        MacAskSetting.changed()
        await fulfillment(of: [heard], timeout: 1)
        NotificationCenter.default.removeObserver(token)
    }

    func testRereadingWithNoModelKeepsTheNextQuestionAndShowsTheReadinessLine() async {
        // The preview double answers no Ask commands on a Mac: reading the setting gives none, as after Remove.
        let store = HomeStore.preview()
        let session = AskSession()
        await MacAskSetting.reread(session, store)
        XCTAssertNil(session.model)
        XCTAssertFalse(AskSession.answersNow(model: session.model), "the next question is kept, with the readiness line saying why")
        XCTAssertNotNil(AskWording.readiness(state: .notStarted, wait: nil, keep: false))
    }

    func testSettingsOffersMobileDataOnlyWhileTheDownloadWaitsForWiFi() {
        XCTAssertTrue(MacAskSetting.offersMobileData(state: .waitingForWiFi, keep: true, network: .mobileOnly))
        XCTAssertTrue(MacAskSetting.offersMobileData(state: .notStarted, keep: true, network: .lowData))
        XCTAssertFalse(MacAskSetting.offersMobileData(state: .notStarted, keep: true, network: .wifi))
        XCTAssertFalse(MacAskSetting.offersMobileData(state: .notStarted, keep: false, network: .mobileOnly))
        XCTAssertFalse(MacAskSetting.offersMobileData(state: .ready, keep: true, network: .mobileOnly))
    }
}
