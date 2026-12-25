import XCTest
@testable import Homefellow

// Two quick taps make one row: each save that starts from a tap runs through a HomeOnce, so a second tap while
// the first is in flight does nothing. Checked against the store with the preview's answers, counting the calls
// that reach the core.
@MainActor
final class HomeSavingTests: XCTestCase {
    private let biscuit = "b15c0000000000000000000000000001"
    private let paws = "9a550000000000000000000000000001"

    /// Two taps of the same save, the second while the first is in flight; how many reached the core.
    private func twoTaps(_ command: String, _ save: @escaping @Sendable (Core) async throws -> Void) async -> Int {
        let runner = RecordingRunner()
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let once = HomeOnce()
        async let first: Void = once.run { _ = try? await store.change { try await save($0) } }
        async let second: Void = once.run { _ = try? await store.change { try await save($0) } }
        _ = await (first, second)
        return runner.names.filter { $0 == command }.count
    }

    func testANotesSaveTwiceMakesOneNote() async {
        let id = biscuit
        let n = await twoTaps("add_note") { _ = try await $0.addNote(id, on: Day("2026-11-24")!, text: "Groomed.") }
        XCTAssertEqual(n, 1)
    }

    func testMoveToNoLongerHereTwiceMovesOnce() async {
        let id = biscuit
        let n = await twoTaps("mark_gone") { _ = try await $0.markGone(id, on: PartialDate("2026-11-24"), why: "rehomed") }
        XCTAssertEqual(n, 1)
    }

    func testAQuestionAnsweredTwiceAnswersOnce() async {
        let n = await twoTaps("answer_question") { _ = try await $0.answerQuestion("internet", .provider(existing: nil, name: "Comcast", forWhom: [])) }
        XCTAssertEqual(n, 1)
    }

    func testWhatForTwiceAddsOneJob() async {
        let (e, p) = (biscuit, paws)
        let n = await twoTaps("add_use") { _ = try await $0.addUse(entity: e, provider: p, job: "groomer") }
        XCTAssertEqual(n, 1)
    }

    func testBringBackTwiceBringsBackOnce() async {
        let id = biscuit
        let n = await twoTaps("bring_back") { _ = try await $0.bringBack(id) }
        XCTAssertEqual(n, 1)
    }

    func testOneAfterAnotherBothRun() async {
        let runner = RecordingRunner()
        let store = HomeStore(runner: runner, preview: true)
        let once = HomeOnce()
        let id = biscuit
        await once.run { _ = try? await store.change { try await $0.addNote(id, on: Day("2026-11-24")!, text: "One.") } }
        await once.run { _ = try? await store.change { try await $0.addNote(id, on: Day("2026-11-24")!, text: "Two.") } }
        XCTAssertEqual(runner.names.filter { $0 == "add_note" }.count, 2)
    }
}
