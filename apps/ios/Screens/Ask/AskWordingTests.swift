import CryptoKit
import XCTest
@testable import Homefellow

/// Ask's logic in its own folder: the chips' and the working line's words, the download's sizes, the suggested
/// questions, the model for a phone's memory, and reading the core's replies as the app reads them.
final class AskWordingTests: XCTestCase {
    private func looked(_ lookup: String, asked: String? = nil, matched: String? = nil, entity: String? = nil, name: String? = nil,
                        from: String? = nil, to: String? = nil, found: Bool = true) -> LookedUp {
        LookedUp(lookup: lookup, asked: asked, matched: matched, entity: entity, name: name, from: from.flatMap(Day.init), to: to.flatMap(Day.init), found: found)
    }

    func testAsksWordsAndReplies() throws {
        let today = Day("2026-11-24")!

        // Chips: what each lookup looked at, in the design's words.
        XCTAssertEqual(AskWording.chip(looked("entity_page", asked: "biscuit", entity: "e", name: "Biscuit"), today: today), "Biscuit's page", "a page")
        XCTAssertEqual(AskWording.chip(looked("entity_page", asked: "Paws & Claws", entity: "p", name: "Paws & Claws"), today: today), "Paws & Claws' page", "a page ending in s")
        XCTAssertEqual(AskWording.chip(looked("todos", asked: "Biscuit", entity: "e", name: "Biscuit"), today: today), "To-dos about Biscuit", "to-dos about")
        XCTAssertEqual(AskWording.chip(looked("todos"), today: today), "To-dos", "to-dos")
        XCTAssertEqual(AskWording.chip(looked("events_between", asked: "this weekend", from: "2026-11-28", to: "2026-11-29"), today: today), "November 28 to 29", "a weekend")
        XCTAssertEqual(AskWording.chip(looked("events_between", asked: "tomorrow", from: "2026-11-25", to: "2026-11-25"), today: today), "Tomorrow", "tomorrow")
        XCTAssertEqual(AskWording.chip(looked("whats_on", asked: "friday", from: "2026-11-27", to: "2026-11-27"), today: today), "Friday, November 27", "the day tool, as the days it read")
        XCTAssertEqual(AskWording.lookingAt(looked("whats_on", asked: "this weekend", from: "2026-11-28", to: "2026-11-29"), today: today), "Checking this weekend…")
        XCTAssertEqual(AskWording.chip(looked("events_between", from: "2026-11-30", to: "2026-12-06"), today: today), "November 30 to December 6", "across months")
        XCTAssertEqual(AskWording.chip(looked("events_between", asked: "Eli", name: "Eli", from: "2026-11-24", to: "2026-11-24"), today: today), "Eli's events, today", "someone's events")
        XCTAssertEqual(AskWording.chip(looked("last_done", asked: "grooming Biscuit", matched: "grooming Biscuit → Take Biscuit to the groomer"), today: today), "Take Biscuit to the groomer", "last done")
        XCTAssertEqual(AskWording.chip(looked("last_done", asked: "the gutters", matched: "the gutters → nothing", found: false), today: today), "When the gutters was done", "last done, nothing")
        XCTAssertEqual(AskWording.chip(looked("find_entity", asked: "the zebra", found: false), today: today), "Looking for the zebra", "found nothing")
        XCTAssertEqual(AskWording.chip(looked("history", asked: "the Honda", entity: "h", name: "the Honda"), today: today), "the Honda's history", "history")
        XCTAssertEqual(AskWording.chip(looked("address_book", asked: "Millers"), today: today), "The address book", "the address book")

        // The line while it works.
        XCTAssertEqual(AskWording.lookingAt(nil, today: today), "Reading your question…", "before any lookup")
        XCTAssertEqual(AskWording.lookingAt(looked("entity_page", asked: "Biscuit", entity: "e", name: "Biscuit"), today: today), "Looking at Biscuit's page…", "a page")
        XCTAssertEqual(AskWording.lookingAt(looked("events_between", asked: "this weekend", from: "2026-11-28", to: "2026-11-29"), today: today), "Checking this weekend…", "the person's words for days")
        XCTAssertEqual(AskWording.lookingAt(looked("events_between", asked: "2026-11-24", from: "2026-11-24", to: "2026-11-24"), today: today), "Checking today…", "a date given as a date")
        XCTAssertEqual(AskWording.lookingAt(looked("todos"), today: today), "Looking at to-dos…", "to-dos")
        XCTAssertEqual(AskWording.lookingAt(looked("last_done", asked: "grooming Biscuit", matched: "grooming Biscuit → Take Biscuit to the groomer"), today: today), "Looking at \u{201C}Take Biscuit to the groomer\u{201D}…")

        // The download's words.
        XCTAssertEqual(AskWording.progress(540_000_000, of: 1_280_835_840), "540 MB of 1.3 GB", "progress")
        XCTAssertEqual(AskWording.size(0), "0 MB", "nothing yet")
        XCTAssertEqual(AskWording.size(-5), "0 MB", "never negative")
        XCTAssertEqual(AskWording.size(999_600_000), "1.0 GB", "rounding up to a gigabyte")

        // The questions an empty chat offers, from the household.
        XCTAssertEqual(AskWording.suggestions(animals: ["Biscuit"], hasVet: true), ["What's on this weekend?", "What needs doing this week?", "Who's Biscuit's vet?"], "with a pet and a vet")
        XCTAssertEqual(AskWording.suggestions(animals: ["Biscuit"], hasVet: false)[2], "When was Biscuit last groomed?", "no vet")
        XCTAssertEqual(AskWording.suggestions(animals: [], hasVet: true).count, 3, "no pets")

        // Settings' Test.
        XCTAssertEqual(AskWording.tested(seconds: 1.234), "It answered in 1.2 s.", "an answer")
        XCTAssertEqual(AskWording.tested(seconds: nil), "Couldn't reach that address. Check it and try again.", "nothing answered")
        XCTAssertEqual(AskWording.tested(seconds: nil, failure: .modelFailed), "That address answered, but not with that model. Check the model's name.")

        // Someone's events: the month keeps its capital, and the chip opens the days.
        XCTAssertEqual(AskWording.chip(looked("events_between", asked: "Nora", entity: "n", name: "Nora", from: "2026-11-23", to: "2026-11-30"), today: today), "Nora's events, November 23 to 30")
        XCTAssertEqual(AskWording.lookingAt(looked("events_between", asked: "2026-11-28", from: "2026-11-28", to: "2026-11-29"), today: today), "Checking November 28 to 29…")

        // The free-space line can't contradict itself: what's needed rounds up, what's free rounds down.
        XCTAssertEqual(AskWording.notEnoughSpace(needed: 1_480_835_840, free: 1_460_000_000), "Ask needs 1.5 GB free. This \(PlatformDevice.word) has 1.4 GB.")
        XCTAssertEqual(AskWording.notEnoughSpace(needed: 732_517_120, free: 600_000_000), "Ask needs 733 MB free. This \(PlatformDevice.word) has 600 MB.")

        // An answer that ended without words says how it ended: never "couldn't find" for what it couldn't finish.
        XCTAssertEqual(AskWording.ended(.gaveUp), "I couldn't answer that. Try asking another way.")
        XCTAssertEqual(AskWording.ended(.cutOff), "That answer ran too long to show. Try asking for less at once.")
        XCTAssertEqual(AskWording.ended(.stopped), "Stopped.")
        XCTAssertFalse(AskWording.computerLine.isEmpty || !AskWording.addressLine.contains("names"), "what leaves the phone includes the names")

        // The model downloaded on its own scales cleanly with device RAM; none below 2.5 GB.
        XCTAssertEqual(SmallModel.forPhone(memory: 9_000_000_000), .pro4b, "12 GB+ / iPad Pro")
        XCTAssertEqual(SmallModel.forPhone(memory: 7_800_000_000), .compact4b, "8 GB iPhone")
        XCTAssertEqual(SmallModel.forPhone(memory: 5_640_000_000), .standard, "6 GB iPhone")
        XCTAssertEqual(SmallModel.forPhone(memory: 3_700_000_000), .lookups, "4 GB iPhone")
        XCTAssertNil(SmallModel.forPhone(memory: 2_000_000_000), "too little memory for any")
        XCTAssertEqual(SmallModel.standard.sizeWords, "about 1.3 GB", "the 2B model size")
        XCTAssertEqual(SmallModel.lookups.sizeWords, "about 535 MB", "the 0.8B model size")

        // The core's replies, read as the app reads them.
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        let line = try decoder.decode(ChatLine.self, from: Data(#"{"id":"x","speaker":"homefellow","text":"October 3.","at":"2026-11-24T18:02:07.120Z","looked_up":[{"lookup":"events_between","asked":"this weekend","from":"2026-11-28","to":"2026-11-29","found":true}],"ending":"gave_up"}"#.utf8))
        XCTAssertEqual(line.ending, .gaveUp, "an ending")
        XCTAssertEqual(line.lookedUp.first?.from, Day("2026-11-28"), "a chip's day")
        let choice = try decoder.decode(AskModelChoice.self, from: Data(#"{"kind":"address","url":"http://192.0.2.10:8080/v1","model":"m"}"#.utf8))
        XCTAssertEqual(choice, .address(url: "http://192.0.2.10:8080/v1", model: "m"), "a model at an address")
        let encoder = JSONEncoder()
        encoder.outputFormatting = .sortedKeys
        XCTAssertEqual(String(decoding: try encoder.encode(AskModelChoice.onDevice(file: "a.gguf")), as: UTF8.self), #"{"file":"a.gguf","kind":"on_device"}"#, "a model on the device, written")
    }

    func testOneChipPerThingAndNothingFoundIsNoChip() {
        let today = Day("2026-11-24")!
        let fiber = [
            looked("find_entity", asked: "North line Fiber", entity: "f", name: "North line Fiber"),
            looked("find_entity", asked: "Northline", entity: "f", name: "North line Fiber"),
            looked("entity_page", asked: "North line Fiber", entity: "f", name: "North line Fiber"),
            looked("find_entity", asked: "the weather", found: false),
            looked("search", asked: "wifi password", found: false),
        ]
        let chips = AskWording.chips(fiber, today: today)
        XCTAssertEqual(chips.map(\.words), ["North line Fiber's page"], "one chip for one thing, the page's words")
        // A search opens nothing: never a chip.
        let searched = [looked("search", asked: "Nora dentist"), looked("entity_page", asked: "Nora", entity: "n", name: "Nora")]
        XCTAssertEqual(AskWording.chips(searched, today: today).map(\.words), ["Nora's page"])
        // Someone's days and their page are two things.
        let nora = [looked("entity_page", asked: "Nora", entity: "n", name: "Nora"), looked("events_between", asked: "Nora", entity: "n", name: "Nora", from: "2026-11-23", to: "2026-12-20")]
        XCTAssertEqual(AskWording.chips(nora, today: today).count, 2)
    }

    func testTheModelsAPhoneCanRunAreOfferedRecommendedFirst() {
        XCTAssertEqual(SmallModel.fitting(memory: 7_800_000_000), [.compact4b, .standard, .lookups])
        XCTAssertEqual(SmallModel.fitting(memory: 6_800_000_000), [.compact4b, .standard, .lookups], "8 GB device with carveout")
        XCTAssertEqual(SmallModel.fitting(memory: 5_640_000_000), [.standard, .lookups])
        XCTAssertEqual(SmallModel.fitting(memory: 3_700_000_000), [.lookups], "no 2B on a 4 GB phone")
        XCTAssertEqual(SmallModel.fitting(memory: 2_000_000_000), [], "a phone that can run none")
        XCTAssertEqual(Set(SmallModel.platformModels.map(\.file)).count, 4)

        // "For testing" override appends models above this device's RAM / platform tier for benchmarking.
        let testingOff = SmallModel.allForTesting(memory: 7_800_000_000, includeAboveTier: false)
        XCTAssertEqual(testingOff, [.compact4b, .standard, .lookups])
        let testingOn = SmallModel.allForTesting(memory: 7_800_000_000, includeAboveTier: true)
        XCTAssertEqual(testingOn.count, SmallModel.all.count)
        XCTAssertEqual(Array(testingOn.prefix(3)), [.compact4b, .standard, .lookups])
        XCTAssertEqual(testingOn[3], .pro4b, "next step up above 8 GB phone is 4B Q5_K_M")
        XCTAssertFalse(SmallModel.compact4b.exceedsTier(memory: 7_800_000_000))
        XCTAssertTrue(SmallModel.pro4b.exceedsTier(memory: 7_800_000_000))
        XCTAssertTrue(SmallModel.formattedMemory(8_042_971_136).contains("7.49 GiB"))

        // Rows a parent can read: the recommended one first, the others by what they are.
        XCTAssertEqual(AskWording.modelRow(.standard, recommended: true), "Recommended for this \(PlatformDevice.word), about 1.3 GB")
        XCTAssertEqual(AskWording.modelRow(.standard, recommended: false), "Balanced for everyday phones, about 1.3 GB")
        XCTAssertEqual(AskWording.modelRow(.lookups, recommended: false), "Smallest, fastest on older phones, about 535 MB")
    }

    func testAListsMarksAreShownAsBullets() {
        XCTAssertEqual(AskWording.shown("Here:\n*   Monday: bins\n    *   7:00 pm\n- Book fair"), "Here:\n• Monday: bins\n    • 7:00 pm\n• Book fair")
        XCTAssertEqual(AskWording.shown("Paws & Claws - the vet"), "Paws & Claws - the vet", "a dash inside a line stays")
    }

    func testAModelIsLoadedAheadOnlyWithRoomForIt() {
        XCTAssertTrue(AskWarming.enoughMemory(for: .standard, available: 3_000_000_000))
        XCTAssertFalse(AskWarming.enoughMemory(for: .standard, available: 2_000_000_000), "a phone short of memory")
        XCTAssertTrue(AskWarming.enoughMemory(for: .standard, available: 0), "the simulator says nothing")
    }

    func testTheAddressIsShownAsItWillBeUsed() {
        XCTAssertEqual(AskWording.addressAsUsed(" http://192.168.1.20:8080/ "), "http://192.168.1.20:8080/v1")
        XCTAssertEqual(AskWording.addressAsUsed("https://models.example.com/api/v1"), "https://models.example.com/api/v1")
        XCTAssertNil(AskWording.addressAsUsed("192.168.1.20:8080"), "not an address yet")
        XCTAssertNil(AskWording.addressAsUsed("http://"))
    }

    func testAskFailuresAreReadFromTheirCodes() {
        let refusal = { (word: String) in CoreRefusal(code: RefusalCode(word: word), message: "", mailboxSaid: nil, looksLike: nil) }
        XCTAssertEqual(AskFailure(refusal("ask_unreachable")), .unreachable)
        XCTAssertEqual(AskFailure(refusal("ask_no_model")), .noModel)
        XCTAssertEqual(AskFailure(refusal("ask_model_broken")), .modelBroken)
        XCTAssertEqual(AskFailure(refusal("ask_unavailable")), .modelBroken)
        XCTAssertEqual(AskFailure(refusal("ask_too_slow")), .tooSlow)
        XCTAssertEqual(AskFailure(refusal("ask_not_home_network")), .notHomeNetwork)
        XCTAssertEqual(AskFailure(refusal("other")), .other)
        XCTAssertNil(AskWording.failure(.noModel, onDevice: true), "no model shows the first time, not a line")
    }
}

/// The download's check: a file's SHA-256, read a megabyte at a time, matches the whole file's.
final class AskDownloadTests: XCTestCase {
    func testAFilesChecksumIsTheWholeFiles() throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("ask-check-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: url) }
        // Three and a half megabytes, so the reading crosses chunks and ends part-way through one.
        let data = Data((0..<(3 * (1 << 20) + (1 << 19))).map { UInt8($0 % 251) })
        try data.write(to: url)
        let want = SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
        XCTAssertEqual(ModelDownloader.sha256(of: url), want)
        XCTAssertNil(ModelDownloader.sha256(of: url.appendingPathExtension("missing")))
    }
    func testWhatLeavesThePhoneNamesTheHomesNamesAndThinkingSaysWhatItCosts() {
        XCTAssertEqual(AskWording.addressLine(names: []), AskWording.addressLine)
        let line = AskWording.addressLine(names: ["Sam", "Jo", "Eli", "Nora", "Biscuit"])
        XCTAssertTrue(line.contains("(Sam, Jo, Eli, Nora and the rest)"), line)
        XCTAssertTrue(AskWording.addressLine(names: ["Sam"]).contains("(Sam)"))
        for t in AskThinking.allCases {
            XCTAssertFalse(AskWording.thinkingLine(t).isEmpty)
            XCTAssertFalse(AskWording.thinkingName(t).isEmpty)
        }
        XCTAssertFalse(SmallModel.lookups.canThink)
        XCTAssertTrue(SmallModel.standard.canThink && SmallModel.compact4b.canThink && SmallModel.pro4b.canThink)
    }

    func testWhereAskRunsFollowsTheChoiceAndSaysWhatLeavesThePhone() {
        XCTAssertEqual(AskPlace(nil), .phone, "nothing chosen: this iPhone, downloaded by itself")
        XCTAssertEqual(AskPlace(.onDevice(file: "a.gguf", thinking: .off)), .phone)
        XCTAssertEqual(AskPlace(.address(url: "http://192.0.2.1:8080/v1", model: "m")), .home)
        XCTAssertTrue(AskWording.placeLine(.phone).contains("Nothing leaves"))
        XCTAssertEqual(AskPlace.allCases.map(AskWording.placeName), ["On this \(PlatformDevice.word)", "A computer at home"])
    }

    func testAThinkingChoiceIsWrittenForTheCoreAndReadBack() throws {
        let choice = AskModelChoice.onDevice(file: "a.gguf", thinking: .short)
        let data = try JSONEncoder().encode(choice)
        XCTAssertTrue(String(decoding: data, as: UTF8.self).contains(#""thinking":"short""#))
        XCTAssertEqual(try JSONDecoder().decode(AskModelChoice.self, from: data), choice)
        XCTAssertEqual(choice.onDeviceFile, "a.gguf")
        XCTAssertEqual(choice.thinking, .short)
        XCTAssertNil(AskModelChoice.onDevice(file: "a.gguf").thinking)
        XCTAssertNil(AskModelChoice.address(url: "http://192.0.2.1:8080/v1", model: "m").onDeviceFile)
    }

    func testTheWorkingLineInPlainWordsNeverHasANumber() {
        let today = Day("2026-11-24")!
        let page = LookedUp(lookup: "entity_page", asked: "Nora", matched: nil, entity: "n", name: "Nora", from: nil, to: nil, found: true)
        let day = LookedUp(lookup: "whats_on", asked: "tomorrow", matched: nil, entity: nil, name: nil, from: Day("2026-11-25"), to: Day("2026-11-25"), found: true)
        XCTAssertEqual(AskWording.working(.loading, running: [], lookedUp: [], today: today), "Getting ready…")
        XCTAssertEqual(AskWording.working(.loading, running: [], lookedUp: [], first: true, today: today), "Waking up. The first answer takes a little longer.")
        XCTAssertEqual(AskWording.working(.reading(done: 512, total: 2048), running: [], lookedUp: [], today: today), "Reading about your home…")
        XCTAssertEqual(AskWording.working(.reading(done: 10, total: 300), running: [], lookedUp: [page], today: today), "Reading what it found…")
        XCTAssertEqual(AskWording.working(.thinking(tokens: 140), running: [], lookedUp: [page], today: today), "Thinking it over…")
        XCTAssertEqual(AskWording.working(.writing(tokens: 3), running: [], lookedUp: [], today: today), "Working out where to look…")
        XCTAssertEqual(AskWording.working(.thinking(tokens: 3), running: [page], lookedUp: [], today: today), "Looking at Nora's page…", "a lookup under way says what it looks at")
        XCTAssertEqual(AskWording.working(nil, running: [day], lookedUp: [], today: today), "Checking tomorrow…")
        for stage: AskStage? in [.loading, .reading(done: 512, total: 2048), .thinking(tokens: 140), .writing(tokens: 3), nil] {
            for running in [[], [page], [day]] {
                XCTAssertNil(AskWording.working(stage, running: running, lookedUp: [page], today: today).rangeOfCharacter(from: .decimalDigits), "\(String(describing: stage))")
            }
        }
        XCTAssertEqual(AskWording.modelName(.onDevice(file: SmallModel.lookups.file, thinking: nil)), "Homefellow Ask 0.8B")
        XCTAssertEqual(AskWording.modelName(.address(url: "http://192.0.2.1:8080/v1", model: "qwen3.5:9b")), "qwen3.5:9b")
    }

    func testWhatThePhoneSaysAboutItsModelHasNoMegabytes() {
        XCTAssertEqual(AskWording.phoneStatus(state: .ready, wait: nil, keep: true), "Ready. Your questions stay on this \(PlatformDevice.word).")
        XCTAssertEqual(AskWording.phoneStatus(state: .downloading(done: 310_000_000, total: 529_000_000), wait: .working, keep: true), "Downloading… 310 MB of 529 MB")
        XCTAssertEqual(AskWording.phoneStatus(state: .damaged, wait: nil, keep: true), "The download didn't come through whole. It'll start again.")
        // A hand-started download refused for room says how much to free, in the chat's line too (ask-m05).
        XCTAssertEqual(AskWording.readiness(state: .notEnoughSpace(needed: 2_000_000_000, free: 800_000_000), wait: nil, keep: true),
                       "Not enough room on this \(PlatformDevice.word): free up 1.2 GB to get Ask ready.")
        XCTAssertEqual(AskWording.phoneStatus(state: .notStarted, wait: .forWiFi, keep: true), "Waiting for Wi-Fi.")
        XCTAssertEqual(AskWording.phoneStatus(state: .notStarted, wait: nil, keep: false), "Off. Turn on Keep Ask ready to download it.")
    }

    func testTheWorkingLineSaysWhatTheModelOnThisIPhoneIsDoing() {
        XCTAssertNil(AskWording.doing(nil, afterLookups: false))
        XCTAssertEqual(AskWording.doing(.loading, afterLookups: false), "Getting ready…")
        XCTAssertEqual(AskWording.doing(.reading(done: 512, total: 2048), afterLookups: false), "Reading your home's details… 25%")
        XCTAssertEqual(AskWording.doing(.reading(done: 2048, total: 2048), afterLookups: true), "Reading what it found… 100%")
        XCTAssertEqual(AskWording.doing(.thinking(tokens: 140), afterLookups: false), "Thinking… 140 tokens")
        XCTAssertEqual(AskWording.doing(.writing(tokens: 3), afterLookups: false), "Choosing what to look up…")
        XCTAssertTrue(AskChatRules.retried(.timedOut) && AskChatRules.retried(.gaveUp) && !AskChatRules.retried(.answered) && !AskChatRules.retried(.stopped))
    }
}
