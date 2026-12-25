import XCTest
@testable import Homefellow

/// A runner that answers as the preview does, records each command, and holds `sync` for a while.
final class RecordingRunner: CoreRunner, @unchecked Sendable {
    var folder: URL? { nil }
    private let inner = PreviewRunner()
    private let lock = NSLock()
    private(set) var names: [String] = []
    var syncTakes: Duration = .zero

    func run(_ json: Data) async -> Data {
        let name = (try? JSONSerialization.jsonObject(with: json) as? [String: Any])?["do"] as? String ?? ""
        lock.withLock { names.append(name) }
        if name == "sync" { try? await Task.sleep(for: syncTakes) }
        return await inner.run(json)
    }
}

/// The store's order of calls: a change saves first, then reads Today and Home again; reads never wait behind a
/// sync.
@MainActor
final class StoreTests: XCTestCase {
    func testAChangeSavesThenReadsAgain() async throws {
        let runner = RecordingRunner()
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let before = store.revision
        let start = runner.names.count
        _ = try await store.change { try await $0.addTodo(NewTodo(title: "Buy stamps")) }
        // The first refresh's key-sync report goes from a detached task and may land at any point: not a read.
        let after = Array(runner.names[start...]).filter { $0 != "set_key_sync" }
        XCTAssertEqual(after.first, "add_todo")
        XCTAssertTrue(after.contains("status") && after.contains("home_lists") && after.contains("today"), "\(after)")
        XCTAssertEqual(store.revision, before + 1)
        XCTAssertTrue(store.todayTodos.contains { $0.title == "Buy stamps" })
    }

    func testConcurrentTodayReadersShareOneAgendaAndReloadAfterAChange() async throws {
        let runner = RecordingRunner()
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let today = TodayModel()
        let first = Task { await today.load(store) }
        let second = Task { await today.load(store) }
        await second.value
        XCTAssertTrue(today.loaded)
        await first.value
        await today.load(store)
        XCTAssertEqual(today.indexGeneration, 1)
        XCTAssertEqual(runner.names.filter { $0 == "agenda" }.count, 1)
        _ = try await store.change { try await $0.addTodo(NewTodo(title: "Buy stamps")) }
        await today.load(store)
        XCTAssertEqual(today.indexGeneration, 2)
        XCTAssertEqual(runner.names.filter { $0 == "agenda" }.count, 2)
    }

    func testAReadDoesntWaitForASync() async throws {
        let runner = RecordingRunner()
        runner.syncTakes = .seconds(3)
        let store = HomeStore(runner: runner, preview: true)
        let core = store.core
        let sync = Task { try await core.sync() }
        try await Task.sleep(for: .milliseconds(100))
        let t = ContinuousClock.now
        _ = try await store.read { try await $0.homeLists() }
        XCTAssertLessThan(ContinuousClock.now - t, .seconds(1))
        sync.cancel()
    }

    func testPreviewSetupCannotResumeOrReplaceAnUnfinishedJoin() throws {
        let suite = "org.homefellow.setup-test." + UUID().uuidString
        let preferences = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { preferences.removePersistentDomain(forName: suite) }
        preferences.set(true, forKey: "setup.underway")
        preferences.set("join:which", forKey: "setup.step")

        let preview = HomeStore(runner: PreviewRunner(), preview: true, setupDefaults: preferences)
        XCTAssertFalse(preview.setupUnderway)
        XCTAssertNil(preview.setupStep)
        preview.beginSetup()
        preview.setupStep = "week:calendars"
        XCTAssertEqual(preview.setupStep, "week:calendars")
        let other = HomeStore(runner: PreviewRunner(), preview: true, setupDefaults: preferences)
        XCTAssertFalse(other.setupUnderway)
        XCTAssertNil(other.setupStep)
        preview.finishSetup()
        XCTAssertTrue(preferences.bool(forKey: "setup.underway"))
        XCTAssertEqual(preferences.string(forKey: "setup.step"), "join:which")
    }

    func testSetupStaysUntilItSaysItsFinished() async {
        let store = HomeStore(runner: PreviewRunner(empty: true), preview: true)
        store.finishSetup()
        await store.refresh()
        XCTAssertEqual(store.phase, .notSetUp)
        _ = try? await store.change { try await $0.startHousehold(mailbox: "https://m.example", household: "The Riveras", yourName: "Sam",
                                                                   deviceName: "Sam's iPhone", timeZone: "America/Chicago", weekStarts: "sunday") }
        XCTAssertEqual(store.phase, .member)
        XCTAssertTrue(store.setupUnderway, "setup carries on once the household exists")
        store.setupStep = "calendars"
        store.finishSetup()
        XCTAssertFalse(store.setupUnderway)
        XCTAssertNil(store.setupStep)
    }
}

@MainActor
final class ListEntryDraftTests: XCTestCase {
    func testItemReturnsToOriginalListOnlyAndNeverReplacesNewTyping() throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        let first = store.listDraft("groceries")
        first.text = "  Oat milk "
        XCTAssertTrue(store.listDraft("costco").text.isEmpty)
        XCTAssertTrue(first === store.listDraft("groceries"))
        let milk = try XCTUnwrap(first.take())
        XCTAssertEqual(milk.text, "Oat milk")
        XCTAssertEqual(milk.list, "groceries")
        XCTAssertNil(first.take())
        first.text = "Bread"
        first.recover(milk)
        XCTAssertEqual(first.text, "Bread")
        XCTAssertEqual(first.unsent.map(\.text), ["Oat milk"])
        XCTAssertNil(store.listDraft("costco").take(retry: milk))
        let retry = try XCTUnwrap(first.take(retry: first.unsent[0]))
        XCTAssertEqual(try retry.request.command.json(), try milk.request.command.json())
        XCTAssertNil(first.take(retry: milk))
        XCTAssertTrue(first.unsent.isEmpty)
        let bread = try XCTUnwrap(first.take())
        XCTAssertEqual(bread.text, "Bread")
        first.recover(bread)
        XCTAssertEqual(first.text, "Bread")
        XCTAssertEqual(try first.take()?.request.command.json(), try bread.request.command.json())
        first.recover(bread)
        first.text = "Tea"
        XCTAssertNotEqual(try first.take()?.request.command.json(), try bread.request.command.json())
        first.text = "Cake"
        first.recover(milk)
        first.remove(first.unsent[0])
        XCTAssertTrue(first.unsent.isEmpty)
    }
}
