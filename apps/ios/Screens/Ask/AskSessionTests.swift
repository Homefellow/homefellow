import XCTest
@testable import Homefellow

// An answer forming while Ask isn't the tab on screen: the core moves a question on only when stepped (its lookups
// and its next model call wait for a step), so the session must go on stepping while hidden, or the answer stalls
// until Ask is opened again. Checked against the preview's three-stage answer.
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

/// A local chat with three cards. The second one is no longer valid at confirmation time.
private final class CardRunner: CoreRunner, @unchecked Sendable {
    var folder: URL? { nil }
    private let inner = PreviewRunner()
    private let lock = NSLock()
    private var stoppedLine: String?
    private func card(_ id: String, _ status: String) -> String {
        """
        {"id":"\(id)","domain":"list","op":"add_items","is_additive":true,"confirm_label":"Add item",
         "title":"Groceries","details":[],"payload":{"items":["Milk"]},"status":\(status)}
        """
    }
    private func line(_ cards: String, ending: String = "answered") -> String {
        """
        {"id":"reply","speaker":"homefellow","text":"","at":"2026-12-12T10:00:00Z",
         "looked_up":[],"ending":"\(ending)","proposals":[\(cards)]}
        """
    }

    func run(_ json: Data) async -> Data {
        let request = (try? JSONSerialization.jsonObject(with: json) as? [String: Any]) ?? [:]
        let id = request["proposal"] as? String ?? ""
        let question = #"{"id":"waiting","speaker":"person","text":"Add milk","at":"2026-12-12T10:00:00Z","looked_up":[]}"#
        if ["ask_step", "ask_stop"].contains(request["do"] as? String ?? ""),
           request["turn"] as? String != "waiting" {
            return Data(#"{"ok":false,"error":"record_changed","message":"Wrong question"}"#.utf8)
        }
        let body: String
        switch request["do"] as? String {
        case "ask_chat" where request["chat"] as? String == "interrupted":
            let stopped = lock.withLock { stoppedLine }
            body = #""lines":[\#(stopped ?? question)],"working":false,"waiting":\#(stopped == nil)"#
        case "ask_stop":
            let saved = card("first", #"{"state":"applied","entry_id":"change","auto":true}"#)
            let stopped = line(saved, ending: "stopped")
            lock.withLock { stoppedLine = stopped }
            body = #""line":\#(stopped)"#
        case "ask_chat":
            let working = request["chat"] as? String == "automatic"
            let cards = ["first", "second", "third"].map { card($0, #"{"state":"pending"}"#) }
            let lines = working ? question : line(cards.joined(separator: ","))
            body = #""lines":[\#(lines)],"working":\#(working),"waiting":\#(working)"#
        case "ask_step":
            let saved = card("first", #"{"state":"applied","entry_id":"change","auto":true}"#)
            body = #""state":"done","line":\#(line(saved))"#
        case "ask_confirm_proposal":
            if id == "third" {
                return Data(#"{"ok":false,"error":"record_changed","message":"Record changed"}"#.utf8)
            }
            if id == "second" {
                return Data(#"{"ok":false,"error":"ask_no_such_proposal","message":"No such proposal"}"#.utf8)
            }
            body = #""done":{"id":"item","entry":"change","repeated":false},"proposal":"# + card(id, #"{"state":"applied","entry_id":"change","auto":false}"#)
        case "ask_dismiss_proposal":
            body = "\"proposal\":" + card(id, #"{"state":"dismissed"}"#)
        case "ask_undo_proposal":
            body = #""undoes":"undo","proposal":"# + card(id, #"{"state":"undone"}"#)
        default:
            return await inner.run(json)
        }
        return Data("{\"ok\":true,\(body)}".utf8)
    }
}

@MainActor
final class AskSessionTests: XCTestCase {
    func testQuestionIDsAreRequiredAndTiedToTheSelectedChat() throws {
        let chat = String(repeating: "a", count: 32)
        let id = String(repeating: "1", count: 32)
        let turn = AskTurn(chat: chat, turn: id)
        XCTAssertEqual(try turn.checked(in: chat), turn)
        XCTAssertThrowsError(try turn.checked(in: id))
        XCTAssertThrowsError(try AskTurn(chat: chat, turn: "unknown").checked(in: nil))
        XCTAssertThrowsError(try CoreJSON.decoder.decode(AskTurn.self, from: Data(#"{"chat":"a"}"#.utf8)))
    }

    func testStaleCardStaysPendingAndAsksForANewSuggestion() async {
        let store = HomeStore(runner: CardRunner(), preview: true)
        let session = AskSession()
        await session.open("review", store)
        let before = store.revision
        let result = await session.confirmProposal(messageId: "reply", proposalId: "third", store: store)
        XCTAssertNil(result)
        XCTAssertTrue(session.confirmationHint?.contains("Ask again") == true)
        XCTAssertEqual(session.lines.last?.proposals?.last?.status, .pending)
        XCTAssertEqual(store.revision, before)
    }

    func testRefusedCardStopsBatchAndOnlyHouseholdChangesAdvanceRevision() async throws {
        let store = HomeStore(runner: CardRunner(), preview: true)
        let session = AskSession()
        await session.open("review", store)
        let before = store.revision
        let allSaved = await session.confirmAllProposals(messageId: "reply", store: store)
        XCTAssertFalse(allSaved)
        XCTAssertEqual(session.lines.last?.proposals?.map(\.status), [
            .applied(entryId: "change", auto: false), .pending, .pending
        ])
        XCTAssertEqual(store.revision, before + 1)
        let dismissed = await session.dismissProposal(messageId: "reply", proposalId: "second", store: store)
        XCTAssertTrue(dismissed)
        XCTAssertEqual(store.revision, before + 1)
        let undone = await session.undoProposal(messageId: "reply", proposalId: "first", store: store)
        XCTAssertTrue(undone)
        XCTAssertEqual(session.lines.last?.proposals?.map(\.status), [.undone, .dismissed, .pending])
        XCTAssertEqual(store.revision, before + 2)
    }

    func testAutomaticAdditionPublishesOneHouseholdChange() async throws {
        let store = HomeStore(runner: CardRunner(), preview: true)
        let session = AskSession()
        let before = store.revision
        await session.open("automatic", store)
        for _ in 0..<100 where store.revision == before { try await Task.sleep(for: .milliseconds(20)) }
        XCTAssertEqual(session.lines.last?.proposals?.first?.status, .applied(entryId: "change", auto: true))
        XCTAssertEqual(store.revision, before + 1)
    }

    func testStopPublishesTheSavedAdditionAndKeepsItsUndoCard() async {
        let store = HomeStore(runner: CardRunner(), preview: true)
        let session = AskSession()
        await session.open("interrupted", store)
        let before = store.revision
        await session.stop(store)
        XCTAssertEqual(session.lines.last?.ending, .stopped)
        XCTAssertEqual(session.lines.last?.proposals?.first?.status, .applied(entryId: "change", auto: true))
        XCTAssertEqual(store.revision, before + 1)
    }

    func testSendingOnlyClearsTheSubmittedWords() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        let session = AskSession()
        let draft = session.draft(store)
        draft.text = "What's on tomorrow?"
        session.submit(store, about: nil)
        draft.text = "Which day is the dentist?"
        for _ in 0..<100 where draft.submitting { try await Task.sleep(for: .milliseconds(10)) }
        XCTAssertFalse(draft.submitting)
        XCTAssertNotNil(session.chat)
        XCTAssertEqual(draft.text, "Which day is the dentist?")
        XCTAssertTrue(session.draft(store).text.isEmpty)
    }

    func testAnAnswerGoesOnFormingWhileAskIsHidden() async throws {
        let runner = RecordingRunner()
        let store = HomeStore(runner: runner, preview: true)
        let session = AskSession()
        session.hiddenInterval = .milliseconds(20)
        await session.load(store)
        await session.send("When was Biscuit last groomed?", store)
        XCTAssertTrue(session.working)
        session.pause()
        for _ in 0..<200 where session.working {
            try await Task.sleep(for: .milliseconds(20))
        }
        XCTAssertFalse(session.working, "the answer stalled while Ask was hidden")
        XCTAssertEqual(session.lines.last?.speaker, .homefellow)
        XCTAssertEqual(session.lines.last?.ending, .answered)
        // Nothing of the answer forming was shown while hidden.
        XCTAssertEqual(session.partial, "")
        session.resume(store)
        XCTAssertFalse(session.hidden)
    }

    /// A question past the core's limit (`ask_question_too_long`) says so in the chat, nothing else.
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
        XCTAssertEqual(AskWording.failure(.questionTooLong, onDevice: false), words, "the same wherever Ask runs")
    }
}
