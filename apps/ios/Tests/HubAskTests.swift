import XCTest
@testable import Homefellow

/// Keeps every command it's given and answers each with `reply`.
private final class HubAskRunner: CoreRunner, @unchecked Sendable {
    var folder: URL? { nil }
    private let lock = NSLock()
    private var kept: [[String: Any]] = []
    private let reply: String
    var last: [String: Any] { lock.withLock { kept.last ?? [:] } }

    init(reply: String) { self.reply = reply }

    func run(_ json: Data) async -> Data {
        let command = (try? JSONSerialization.jsonObject(with: json) as? [String: Any]) ?? [:]
        lock.withLock { kept.append(command) }
        return Data(reply.utf8)
    }
}

/// Ask through the home hub (docs/ffi.md, "Home hub"; docs/app.md, "Ask through Home hub"): `hub_ask_start` and
/// `hub_ask_poll` read and sent exactly as crates/ffi has them, the question waiting kept on this iPhone and picked up
/// again, nothing of it in a household of phones only, and its words plain. The Riveras' hub answers in the preview.
final class HubAskTests: XCTestCase {
    private let hubID = PreviewHub.device

    private func decode<T: Decodable>(_ json: String, as: T.Type = T.self) throws -> T {
        try CoreJSON.decoder.decode(T.self, from: Data(json.utf8))
    }

    private func suite() throws -> UserDefaults {
        try XCTUnwrap(UserDefaults(suiteName: "hub-ask-test-\(UUID().uuidString)"))
    }

    // MARK: The commands

    func testAQuestionLeftWithTheHubReadsAsTheCoreSendsIt() throws {
        let running: HubAskJob = try decode("""
        {"ok": true, "job_id": "9f2c41aa", "status": "running", "answer": null, "tools_used": [], "error_code": null, "error": null,
         "created_at": "2026-11-29T15:30:00Z", "finished_at": null}
        """)
        XCTAssertEqual(running, HubAskJob(jobId: "9f2c41aa", status: .running, createdAt: "2026-11-29T15:30:00Z"))

        let done: HubAskJob = try decode("""
        {"job_id": "9f2c41aa", "status": "done", "answer": "Biscuit's vet is Paws & Claws.", "tools_used": ["entity_page", "address_book"],
         "error_code": null, "error": null, "created_at": "2026-11-29T15:30:00Z", "finished_at": "2026-11-29T15:30:09Z"}
        """)
        XCTAssertEqual(done.status, .done)
        XCTAssertEqual(done.answer, "Biscuit's vet is Paws & Claws.")
        XCTAssertEqual(done.toolsUsed, ["entity_page", "address_book"])
        XCTAssertEqual(done.finishedAt, "2026-11-29T15:30:09Z")

        let failed: HubAskJob = try decode("""
        {"job_id": "9f2c41ab", "status": "failed", "answer": null, "tools_used": [], "error_code": "ask_too_slow", "error": "the model took too long"}
        """)
        XCTAssertEqual(failed.status, .failed)
        XCTAssertEqual(failed.errorCode, "ask_too_slow")

        // The hub's own answer, which leaves out what it hasn't got.
        let bare: HubAskJob = try decode(#"{"job_id": "9f2c41ac", "status": "running"}"#)
        XCTAssertEqual(bare.toolsUsed, [])
        XCTAssertNil(bare.answer)
        let later: HubAskJob = try decode(#"{"job_id": "9f2c41ad", "status": "cancelled"}"#)
        XCTAssertEqual(later.status, .failed, "a word this app doesn't know yet never leaves it waiting")
    }

    func testTheCommandsSendTheirFields() async throws {
        let runner = HubAskRunner(reply: #"{"ok": true, "job_id": "9f2c41aa", "status": "running", "tools_used": []}"#)
        let core = Core(runner: runner)
        let turns = (1...8).map { HubAskTurn(question: "Question \($0)", answer: "Answer \($0)") }
        let job = try await core.hubAskStart(hubUrl: "http://home.local:7420", hubDeviceId: hubID, question: "And his vet?",
                                             today: Day("2026-11-29"), history: turns)
        XCTAssertEqual(job.jobId, "9f2c41aa")
        XCTAssertEqual(runner.last["do"] as? String, "hub_ask_start")
        XCTAssertEqual(runner.last["hub_url"] as? String, "http://home.local:7420")
        XCTAssertEqual(runner.last["hub_device_id"] as? String, hubID)
        XCTAssertEqual(runner.last["question"] as? String, "And his vet?")
        XCTAssertEqual(runner.last["today"] as? String, "2026-11-29")
        XCTAssertNil(runner.last["id"], "a read: no command id")
        let history = try XCTUnwrap(runner.last["history"] as? [[String: Any]])
        XCTAssertEqual(history.count, HubAskTurn.maxTurns, "the newest six")
        XCTAssertEqual(history.first?["question"] as? String, "Question 3")
        XCTAssertEqual(history.last?["answer"] as? String, "Answer 8")
        for turn in history {
            XCTAssertEqual(Set(turn.keys), ["question", "answer"], "the core refuses any other field")
        }

        _ = try await core.hubAskStart(hubUrl: "iroh://" + String(repeating: "cd", count: 32), hubDeviceId: hubID, question: "Who's Biscuit's vet?",
                                       today: nil, history: [])
        XCTAssertNil(runner.last["today"], "left out: the hub's own today")
        XCTAssertNil(runner.last["history"], "a new chat has no earlier turns")

        _ = try await core.hubAskPoll(hubUrl: "http://home.local:7420", hubDeviceId: hubID, jobId: "9f2c41aa")
        XCTAssertEqual(runner.last["do"] as? String, "hub_ask_poll")
        XCTAssertEqual(runner.last["job_id"] as? String, "9f2c41aa")
        XCTAssertEqual(runner.last["hub_device_id"] as? String, hubID)
    }

    func testEarlierTurnsAreCutToWhatTheCoreTakes() {
        let long = String(repeating: "a", count: 2500)
        XCTAssertEqual(HubAskTurn(question: "Who's Biscuit's vet?", answer: long).answer.unicodeScalars.count, 2000)
        // Counted as Rust counts characters: a flag is two, a family emoji seven.
        let flags = String(repeating: "🇺🇸", count: 1500)
        XCTAssertEqual(HubAskTurn.clipped(flags).unicodeScalars.count, 2000)
        XCTAssertEqual(HubAskTurn.clipped("Paws & Claws"), "Paws & Claws")
    }

    // MARK: Kept on this iPhone

    func testTheQuestionWaitingIsKeptWithItsFourFields() throws {
        let defaults = try suite()
        let waiting = HubAskPending(jobId: "9f2c41aa", question: "Who's Biscuit's vet?", hubDeviceId: hubID,
                                    startedAt: Date(timeIntervalSince1970: 1_796_000_000))
        HubAskKept.keep(waiting, in: defaults)
        XCTAssertEqual(HubAskKept.pending(in: defaults), waiting)
        let raw = try XCTUnwrap(JSONSerialization.jsonObject(with: XCTUnwrap(defaults.data(forKey: HubAskKept.pendingKey))) as? [String: Any])
        XCTAssertEqual(Set(raw.keys), ["job_id", "question", "hub_device_id", "started_at"])
        XCTAssertEqual(raw["hub_device_id"] as? String, hubID)
        HubAskKept.keep(nil, in: defaults)
        XCTAssertNil(HubAskKept.pending(in: defaults))
        XCTAssertNil(defaults.object(forKey: HubAskKept.pendingKey))

        XCTAssertFalse(HubAskKept.enabled(in: defaults), "off until someone here turns it on")
        let chat = (1...25).map { HubAskExchange(jobId: "j\($0)", question: "Q\($0)", answer: "A\($0)", toolsUsed: ["whats_on"], at: "") }
        HubAskKept.keep(chat, in: defaults)
        XCTAssertEqual(HubAskKept.chat(in: defaults).map(\.jobId), (6...25).map { "j\($0)" }, "the newest twenty")
    }

    @MainActor
    func testAQuestionIsLeftWithTheHubAndPickedUpAgainLater() async throws {
        defer { UserDefaults.standard.removeObject(forKey: HubAddress.key(hubID)) }
        UserDefaults.standard.set(PreviewHub.address, forKey: HubAddress.key(hubID))
        let store = HomeStore(runner: PreviewRunner(hub: true), preview: true)
        await store.refresh()
        XCTAssertTrue(store.hubReady)
        let defaults = try suite()
        let chat = HubAskChat(defaults: defaults)
        XCTAssertFalse(chat.isOn(store), "off until someone here turns it on")
        chat.setEnabled(true)
        XCTAssertTrue(chat.isOn(store))
        XCTAssertTrue(HubAskKept.enabled(in: defaults))

        await chat.ask("Who's Biscuit's vet?", store)
        let waiting = try XCTUnwrap(chat.pending, "the hub took it")
        XCTAssertEqual(waiting.question, "Who's Biscuit's vet?")
        XCTAssertEqual(waiting.hubDeviceId, hubID)
        XCTAssertEqual(HubAskKept.pending(in: defaults), waiting, "kept the moment the hub took it")
        XCTAssertTrue(chat.working)
        XCTAssertEqual(chat.lines.map(\.speaker), [.person], "the question shows while it's answered")

        // The phone is put down: nothing more is asked here, and the question stays kept.
        chat.pause()
        XCTAssertEqual(HubAskKept.pending(in: defaults), waiting)

        // Opened again later (a new chat object, from the same settings): it's picked up and answered.
        let later = HubAskChat(defaults: defaults)
        XCTAssertEqual(later.pending, waiting)
        later.resume(store)
        for _ in 0..<60 where later.pending != nil { try await Task.sleep(for: .milliseconds(100)) }
        XCTAssertNil(later.pending, "answered")
        XCTAssertNil(HubAskKept.pending(in: defaults), "let go of once answered")
        XCTAssertNil(later.trouble)
        XCTAssertEqual(later.exchanges.map(\.answer), ["Biscuit's vet is Paws & Claws, on Main Street. Their number is in the address book."])
        XCTAssertEqual(HubAskKept.chat(in: defaults), later.exchanges, "the chat is kept with it")
        let answer = try XCTUnwrap(later.lines.last)
        XCTAssertEqual(answer.speaker, .homefellow)
        XCTAssertEqual(answer.lookedUp.map(\.lookup), ["entity_page", "address_book"])
        XCTAssertTrue(answer.lookedUp.allSatisfy(\.found))
        XCTAssertEqual(HubAskTrail.chips(later.exchanges[0].toolsUsed), ["A page", "The address book"])
        XCTAssertEqual(later.history, [HubAskTurn(question: "Who's Biscuit's vet?", answer: later.exchanges[0].answer)],
                       "the next question is sent with this one")

        // A new chat forgets the turns and any question waiting.
        await later.ask("What's on this weekend?", store)
        XCTAssertNotNil(later.pending)
        later.clear()
        XCTAssertNil(later.pending)
        XCTAssertTrue(later.exchanges.isEmpty)
        XCTAssertNil(HubAskKept.pending(in: defaults))
        XCTAssertTrue(HubAskKept.chat(in: defaults).isEmpty)
    }

    @MainActor
    func testStoppingLetsGoOfTheQuestionWaitingAndTryAgainAsksItAgain() async throws {
        defer { UserDefaults.standard.removeObject(forKey: HubAddress.key(hubID)) }
        UserDefaults.standard.set(PreviewHub.address, forKey: HubAddress.key(hubID))
        let store = HomeStore(runner: PreviewRunner(hub: true), preview: true)
        await store.refresh()
        let defaults = try suite()
        let chat = HubAskChat(defaults: defaults)
        chat.setEnabled(true)
        await chat.ask("When was Biscuit last groomed?", store)
        XCTAssertNotNil(chat.pending)
        chat.stop()
        XCTAssertNil(chat.pending)
        XCTAssertNil(HubAskKept.pending(in: defaults))
        XCTAssertEqual(chat.trouble?.words, HubAskWords.stopped)
        XCTAssertEqual(chat.trouble?.isWait, true, "stopping is said quietly")
        XCTAssertEqual(chat.lines.last?.text, "When was Biscuit last groomed?", "the question stays, to ask again")
        await chat.retry(store)
        XCTAssertNotNil(chat.pending, "left with the hub again")
        XCTAssertNil(chat.trouble)
        chat.clear()
    }

    @MainActor
    func testAQuestionLeftWithAnotherHubIsLetGo() async throws {
        defer { UserDefaults.standard.removeObject(forKey: HubAddress.key(hubID)) }
        UserDefaults.standard.set(PreviewHub.address, forKey: HubAddress.key(hubID))
        let store = HomeStore(runner: PreviewRunner(hub: true), preview: true)
        await store.refresh()
        let defaults = try suite()
        HubAskKept.setEnabled(true, in: defaults)
        HubAskKept.keep(HubAskPending(jobId: "9f2c41aa", question: "Who's Biscuit's vet?", hubDeviceId: "40b00000000000000000000000000009", startedAt: .now),
                        in: defaults)
        let chat = HubAskChat(defaults: defaults)
        chat.resume(store)
        XCTAssertNil(chat.pending)
        XCTAssertNil(HubAskKept.pending(in: defaults))
    }

    // MARK: Phones only

    @MainActor
    func testAPhonesOnlyHouseholdShowsNothingOfAskThroughTheHub() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let defaults = try suite()
        HubAskKept.setEnabled(true, in: defaults)
        let chat = HubAskChat(defaults: defaults)
        XCTAssertTrue(chat.enabled)
        XCTAssertFalse(chat.isOn(store), "no hub: Ask answers as it always has")
        XCTAssertFalse(HubAskChat.offered(hub: store.hub), "and Ask's settings offer no switch")
        await chat.ask("Who's Biscuit's vet?", store)
        XCTAssertNil(chat.pending, "nothing is left with a hub that isn't there")

        let noAddress = HubPlace(device: hubID, name: "Home hub", address: nil)
        XCTAssertFalse(HubAskChat.offered(hub: noAddress), "a hub this iPhone doesn't know the address of shows nothing")
        XCTAssertFalse(HubAskChat.isOn(enabled: true, hub: noAddress))
        for address in ["http://home.local:7420", "https://home.example", "iroh://" + String(repeating: "cd", count: 32)] {
            let hub = HubPlace(device: hubID, name: "Home hub", address: address)
            XCTAssertTrue(HubAskChat.offered(hub: hub))
            XCTAssertTrue(HubAskChat.isOn(enabled: true, hub: hub))
            XCTAssertFalse(HubAskChat.isOn(enabled: false, hub: hub), "off until turned on: Ask as it was")
        }
    }

    // MARK: Asking after it

    func testItIsAskedAfterOftenAtFirstThenLessOften() {
        XCTAssertEqual(HubAskChat.gap(afterPolls: 1), .seconds(1))
        XCTAssertEqual(HubAskChat.gap(afterPolls: HubAskChat.quickPolls - 1), .seconds(1))
        XCTAssertEqual(HubAskChat.gap(afterPolls: HubAskChat.quickPolls), .seconds(2))
        XCTAssertEqual(HubAskChat.gap(afterPolls: 500), .seconds(2))
        XCTAssertGreaterThan(HubAskChat.longest, 5 * 60, "past the hub's own limit, which fails it first")
    }

    // MARK: Words

    func testWhatGoesWrongIsSaidPlainly() {
        func refused(_ status: Int, said: String? = nil) -> CoreRefusal {
            var r = CoreRefusal(code: .refused, message: "hub", mailboxSaid: said, looksLike: nil)
            r.status = status
            return r
        }
        let unreachable = CoreRefusal(code: .noAnswer, message: "hub", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(HubAskWords.trouble(unreachable, started: false, device: "iPhone"), HubAskTrouble(words: HubAskWords.cantReach, isWait: true))
        XCTAssertEqual(HubAskWords.trouble(unreachable, started: true, device: "iPhone").words, HubAskWords.cantReachStill)
        XCTAssertFalse(HubAskWords.letGoOf(unreachable), "away from home, the question stays with the hub")
        XCTAssertEqual(HubAskWords.trouble(refused(404), started: false, device: "iPhone").words, HubAskWords.askOff)
        XCTAssertEqual(HubAskWords.trouble(refused(404), started: true, device: "iPhone").words, HubAskWords.letGo)
        XCTAssertTrue(HubAskWords.letGoOf(refused(404)))
        XCTAssertEqual(HubAskWords.trouble(refused(403), started: true, device: "iPad").words, "Your home hub doesn't know this iPad yet. Try again in a moment.")
        XCTAssertEqual(HubAskWords.trouble(refused(429), started: false, device: "iPhone"), HubAskTrouble(words: HubAskWords.busy, isWait: true))
        XCTAssertFalse(HubAskWords.letGoOf(refused(429)))
        XCTAssertEqual(HubAskWords.trouble(refused(401, said: "stale"), started: true, device: "iPhone").isWait, true)
        XCTAssertEqual(HubAskWords.failed("ask_too_slow").words, HubAskWords.tooSlow)
        XCTAssertEqual(HubAskWords.failed("ask_unreachable").words, HubAskWords.unreachableModel)
        XCTAssertEqual(HubAskWords.failed("ask_model_failed").words, HubAskWords.modelFailed)
        XCTAssertEqual(HubAskWords.failed("ask_core").words, HubAskWords.couldntAnswer)
        XCTAssertFalse(HubAskWords.failed(nil).isWait, "a question that failed is said in red")
    }

    func testTheWordsKeepToTheWordingGuide() {
        XCTAssertEqual(HubAskWords.toggle, "Ask through Home hub")
        XCTAssertEqual(HubAskWords.toggleLine(device: "iPhone"),
                       "Leaves questions with your Home hub so they finish even when you put this iPhone down or head out.")
        XCTAssertEqual(HubAskWords.asking, "Asking your home hub…")
        XCTAssertEqual(HubAskWords.stillWorking, "Still working on it…")
        let words = HubAskWords.all(device: "iPhone") + HubAskWords.all(device: "iPad") + HubAskTrail.chips(["entity_page", "whats_on", "todos",
            "last_done", "search", "address_book", "history", "something_new"])
        for w in words {
            for banned in ["node", "server", "sync", "API", "LLM", "token", "device"] {
                XCTAssertFalse(w.localizedCaseInsensitiveContains(banned), "\"\(w)\" says \(banned)")
            }
            XCTAssertFalse(w.contains("!"), "\"\(w)\" shouts")
            XCTAssertEqual(w.first.map { String($0) }, w.first.map { String($0).uppercased() }, "\"\(w)\" is sentence case")
        }
    }
}
