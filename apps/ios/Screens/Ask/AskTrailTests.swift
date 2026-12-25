import SwiftUI
import UIKit
import XCTest
@testable import Homefellow

// The trail (AskTrail.swift), the drawer's list (AskDrawer.swift), the mic (DictationState.swift) and the switches
// for testing, checked without a model or a microphone.
@MainActor
final class AskTrailTests: XCTestCase {
    private let today = Day("2026-11-24")!

    private func looked(_ lookup: String, asked: String? = nil, entity: String? = nil, name: String? = nil, from: String? = nil, to: String? = nil,
                        found: Bool = true, matched: String? = nil, args: String? = nil, ms: Int? = nil, rows: Int? = nil) -> LookedUp {
        LookedUp(lookup: lookup, asked: asked, matched: matched, entity: entity, name: name, from: from.flatMap(Day.init), to: to.flatMap(Day.init),
                 found: found, args: args, ms: ms, rows: rows)
    }

    // MARK: The trail's states

    func testAChipRunsThenSettlesAndAFoundNothingChipStaysQuiet() {
        let biscuit = looked("entity_page", asked: "Biscuit", entity: "b", name: "Biscuit")
        let weekend = looked("whats_on", asked: "this weekend", from: "2026-11-28", to: "2026-11-29")
        let none = looked("search", asked: "grooming booked", found: false)
        // Under way: a chip for each, running, by what it was asked.
        let running = AskTrail.chips(done: [], running: [looked("entity_page", asked: "Biscuit", entity: "b", name: "Biscuit"), looked("whats_on", asked: "this weekend")],
                                     showNothing: true, today: today)
        XCTAssertEqual(running.map(\.state), [.running, .running])
        XCTAssertEqual(running.map(\.words), ["Biscuit", "This weekend"])
        XCTAssertFalse(running.contains { $0.opens }, "a running chip opens nothing yet")
        // Ended: found ones open what they name; the one that found nothing stays, dashed, and opens nothing.
        let done = AskTrail.chips(done: [biscuit, weekend, none], showNothing: true, today: today)
        XCTAssertEqual(done.map(\.state), [.found, .found, .nothing])
        XCTAssertEqual(done.map(\.words), ["Biscuit", "This weekend", "Nothing about \u{201C}grooming booked\u{201D}"])
        XCTAssertEqual(done.map(\.opens), [true, true, false])
        XCTAssertEqual(done[0].glyph, .face("b", "Biscuit"))
        XCTAssertEqual(done[1].glyph, .days)
        XCTAssertEqual(done[2].glyph, .search)
        // "Show lookups that found nothing" off: only what was found.
        XCTAssertEqual(AskTrail.chips(done: [biscuit, weekend, none], showNothing: false, today: today).map(\.state), [.found, .found])
        XCTAssertEqual(AskTrail.label(working: true), "Looking")
        XCTAssertEqual(AskTrail.label(working: false), "Looked at")
    }

    func testFoundNothingIsSaidPlainly() {
        XCTAssertEqual(AskTrail.nothingWords(looked("whats_on", asked: "sunday", from: "2026-11-29", to: "2026-11-29", found: false), today: today), "Nothing on Sunday")
        XCTAssertEqual(AskTrail.nothingWords(looked("whats_on", asked: "tomorrow", found: false), today: today), "Nothing tomorrow")
        XCTAssertEqual(AskTrail.nothingWords(looked("whats_on", asked: "this weekend", found: false), today: today), "Nothing this weekend")
        XCTAssertEqual(AskTrail.nothingWords(looked("todos", asked: "Ivy", name: "Ivy", found: false), today: today), "No to-dos about Ivy")
        XCTAssertEqual(AskTrail.nothingWords(looked("entity_page", asked: "zebra", found: false), today: today), "No page for \u{201C}zebra\u{201D}")
    }

    func testPageAndWorkHistoryEachOpenTheSameRecordInEitherOrder() {
        let page = looked("entity_page", entity: "b", name: "Biscuit")
        let work = looked("last_done", entity: "b", name: "Biscuit", matched: "Biscuit grooming → a note about Biscuit")
        for pair in [[work, page], [page, work]] {
            let chips = AskTrail.chips(done: pair + pair, showNothing: true, today: today)
            XCTAssertEqual(chips.map(\.lookup), pair)
            XCTAssertEqual(chips.map(\.opens), [true, true])
        }
    }

    func testTheSameThingIsOneChipAndPastFiveTheTrailFolds() {
        let page = looked("entity_page", asked: "Biscuit", entity: "b", name: "Biscuit")
        let again = looked("entity_page", asked: "the dog", entity: "b", name: "Biscuit")
        XCTAssertEqual(AskTrail.chips(done: [page, again], showNothing: true, today: today).count, 1)
        let many = (0..<7).map { looked("entity_page", asked: "N\($0)", entity: "e\($0)", name: "N\($0)") }
        let chips = AskTrail.chips(done: many, showNothing: true, today: today)
        let folded = AskTrail.folded(chips, unfolded: false)
        XCTAssertEqual(folded.shown.count, 4)
        XCTAssertEqual(folded.more, 3)
        XCTAssertEqual(AskTrail.folded(chips, unfolded: true).shown.count, 7)
        XCTAssertEqual(AskTrail.folded(Array(chips.prefix(5)), unfolded: false).more, 0, "five fit")
    }

    func testDebugShowsEachLookupAndTheWorkingsCopyHasThemAll() {
        let l = looked("whats_on", asked: "tomorrow", from: "2026-11-25", to: "2026-11-25", args: #"{"when":"tomorrow"}"#, ms: 41, rows: 3)
        XCTAssertEqual(AskTrail.debugLines(l), [#"whats_on {"when":"tomorrow"}"#, "41 ms, 3 rows"])
        XCTAssertEqual(AskTrail.debugLines(looked("search", asked: "x", args: #"{"words":"x"}"#)), [#"search {"words":"x"}"#], "under way: no time yet")
        let line = ChatLine(id: "a", speaker: .homefellow, text: "The book fair at 3:00 pm.", at: "2026-11-24T18:00:00.000Z", lookedUp: [l], ending: .answered,
                            timings: "2 calls, 4.1 s")
        let w = AskTrail.workings(question: "whats on tomorrow", line: line, model: "Homefellow Ask 0.8B")
        XCTAssertTrue(w.contains("Question: whats on tomorrow"))
        XCTAssertTrue(w.contains(#"Lookup: whats_on {"when":"tomorrow"}; found; 41 ms; 3 rows"#), w)
        XCTAssertTrue(w.contains("Answer: The book fair at 3:00 pm."))
        XCTAssertTrue(w.contains("Timings: 2 calls, 4.1 s"))
    }

    func testDebugIsOffAndFoundNothingShownUntilChanged() {
        XCTAssertFalse(AskWorking.shownByDefault)
        XCTAssertTrue(AskTrail.showNothingByDefault)
    }

    // MARK: A home hub's answer

    func testAHomeHubsLookupsAreChipsInTheTrailsOwnWords() {
        // The hub says only which lookups it ran: each is a found chip, once, with the words the trail gives it.
        let tools = ["entity_page", "whats_on", "todos", "last_done", "search", "address_book", "history", "find_entity", "events_between", "something_new"]
        for tool in tools {
            let chips = AskTrail.chips(done: HubAskTrail.lookedUp([tool]), showNothing: true, today: today)
            XCTAssertEqual(chips.map(\.words), [HubAskTrail.words(tool)], tool)
            XCTAssertEqual(chips.first?.state, .found)
        }
        XCTAssertEqual(AskTrail.chips(done: HubAskTrail.lookedUp(["address_book"]), showNothing: true, today: today).map(\.words), ["The address book"])
        XCTAssertEqual(HubAskTrail.lookedUp(["whats_on", "whats_on", " ", "address_book"]).map(\.lookup), ["whats_on", "address_book"])
        XCTAssertEqual(HubAskTrail.chips(["entity_page", "find_entity", "address_book"]), ["A page", "The address book"])
        XCTAssertFalse(AskTrail.chips(done: HubAskTrail.lookedUp(["entity_page"]), showNothing: true, today: today)[0].opens,
                       "a page known by name alone opens nothing")
    }

    // MARK: The drawer

    private func chat(_ id: String, _ title: String, _ lastAt: String, questions: [String] = []) -> ChatSummary {
        ChatSummary(id: id, title: title, startedAt: lastAt, lastAt: lastAt, about: [], days: false, questions: questions)
    }

    func testChatsAreGroupedByWhenTheyWereLastAsked() {
        let zone = TimeZone(identifier: "America/Chicago")!
        // Today is Tuesday, November 24 in Chicago.
        let chats = [
            chat("1", "Biscuit's grooming", "2026-11-24T22:12:00.000Z"),
            chat("2", "Honda registration", "2026-11-24T00:40:00.000Z"),
            chat("3", "Ivy's flu jab", "2026-11-23T18:00:00.000Z"),
            chat("4", "This weekend", "2026-11-19T18:00:00.000Z"),
            chat("5", "Biscuit's vet", "2026-10-09T18:00:00.000Z"),
        ]
        let groups = AskDrawerList.groups(chats, today: today, zone: zone)
        XCTAssertEqual(groups.map(\.name), ["Today", "Yesterday", "Earlier this week", "Earlier"])
        XCTAssertEqual(groups.map { $0.chats.map(\.id) }, [["1"], ["2", "3"], ["4"], ["5"]])
        XCTAssertEqual(AskDrawerList.when("2026-11-24T22:12:00.000Z", today: today, zone: zone), "4:12 pm")
        XCTAssertEqual(AskDrawerList.when("2026-10-09T18:00:00.000Z", today: today, zone: zone), "October 9")
        XCTAssertEqual(AskDrawerList.groups([], today: today, zone: zone).count, 0, "no empty groups")
    }

    func testTheSearchFindsTitlesAndQuestionsWhateverTheirCase() {
        let chats = [chat("1", "Biscuit's grooming", "2026-11-24T22:12:00.000Z", questions: ["Who's Biscuit's vet?"]),
                     chat("2", "Café plans", "2026-11-24T22:12:00.000Z")]
        XCTAssertEqual(AskDrawerList.matching(chats, "VET").map(\.id), ["1"], "a question's words")
        XCTAssertEqual(AskDrawerList.matching(chats, "cafe").map(\.id), ["2"], "accents aside")
        XCTAssertEqual(AskDrawerList.matching(chats, "  ").count, 2, "nothing typed: all")
        XCTAssertTrue(AskDrawerList.matching(chats, "zebra").isEmpty)
    }

    // MARK: Dictation, with a scripted recogniser

    func testDictationShowsWordsLiveAndStopLeavesThemNeverSending() async throws {
        let script = ScriptedSpeech(["when", "is", "the", "dentist"], gap: .milliseconds(5))
        let mic = AskDictation(recogniser: script)
        await mic.check()
        XCTAssertTrue(mic.offered)
        mic.begin(vocabulary: ["Nora", "Biscuit"])
        XCTAssertTrue(mic.isListening)
        for _ in 0..<200 {
            if case .listening(let final, let guess) = mic.state, final == "when is the dentist", guess.isEmpty { break }
            try await Task.sleep(for: .milliseconds(5))
        }
        XCTAssertEqual(script.startedWith, ["Nora", "Biscuit"], "the family's names as words to expect")
        let words = await mic.stop()
        XCTAssertEqual(words, "When is the dentist")
        XCTAssertEqual(mic.state, .idle)
        XCTAssertTrue(script.stopped)
    }

    func testAGuessShowsBeforeItSettlesAndCancelKeepsNothing() async throws {
        let script = ScriptedSpeech(["what's", "on", "tomorrow"], gap: .milliseconds(40))
        let mic = AskDictation(recogniser: script)
        mic.begin(vocabulary: [])
        var sawGuess = false
        for _ in 0..<100 {
            if case .listening(_, let guess) = mic.state, !guess.isEmpty { sawGuess = true; break }
            try await Task.sleep(for: .milliseconds(5))
        }
        XCTAssertTrue(sawGuess, "the quick guess, in ink 2, before the words settle")
        await mic.cancel()
        XCTAssertEqual(mic.state, .idle)
        XCTAssertEqual(mic.words, "")
        XCTAssertTrue(script.cancelled)
    }

    func testWithNoSpeechOnThePhoneAloneThereIsNoMic() async {
        let none = AskDictation(recogniser: nil)
        XCTAssertFalse(none.offered)
        let script = ScriptedSpeech([])
        script.isAvailable = false
        let unavailable = AskDictation(recogniser: script)
        await unavailable.check()
        XCTAssertFalse(unavailable.offered)
        XCTAssertEqual(AskDictation.tidy("  when is it "), "When is it")
    }

    // MARK: The drawer's search

    func testTheSearchClearsAndCancelsAsTheIPhonesOwn() {
        var typed = ""
        let binding = Binding(get: { typed }, set: { typed = $0 })
        let search = AskDrawerSearch.Coordinator(text: binding)
        let bar = UISearchBar()
        bar.delegate = search
        // Typing, and the clear button (which sets the text to nothing), reach the list's filter.
        search.searchBar(bar, textDidChange: "biscuit")
        XCTAssertEqual(typed, "biscuit")
        search.searchBar(bar, textDidChange: "")
        XCTAssertEqual(typed, "")
        // Cancel shows while typing; it clears the field and goes.
        search.searchBarTextDidBeginEditing(bar)
        XCTAssertTrue(bar.showsCancelButton)
        bar.text = "vet"
        search.searchBar(bar, textDidChange: "vet")
        search.searchBarCancelButtonClicked(bar)
        XCTAssertEqual(typed, "")
        XCTAssertEqual(bar.text, "")
        XCTAssertFalse(bar.showsCancelButton)
    }
}
