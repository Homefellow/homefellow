import Foundation
import XCTest
@testable import Homefellow

/// A real store over the Rivera preview. Hold one read as if the read
/// queue finishes after a sync changed this tablet's layout.
private actor ChangingTablet: CoreRunner {
    nonisolated let folder: URL? = nil
    private let preview = PreviewRunner()
    private var screen = false
    private var unknown = false
    func setUnknown(_ value: Bool) { unknown = value }
    private var child = false
    private var revision = "original"
    private var overlap = false
    private var hold = false
    private var waiting: CheckedContinuation<Void, Never>?

    func set(screen: Bool, child: Bool = false, revision: String? = nil) {
        self.screen = screen
        self.child = child
        if let revision { self.revision = revision }
    }

    func resumeStatusDuringHousehold() { overlap = true }
    func holdNextStatus() { hold = true }
    func resume() {
        hold = false
        waiting?.resume()
        waiting = nil
    }
    func untilWaiting() async throws {
        for _ in 0..<200 {
            if waiting != nil { return }
            try await Task.sleep(for: .milliseconds(10))
        }
        throw FixtureFailure.readDidNotStart
    }

    enum FixtureFailure: Error { case readDidNotStart }

    func run(_ json: Data) async -> Data {
        let reply = await preview.run(json)
        let op = (try? JSONSerialization.jsonObject(with: json) as? [String: Any])?["do"] as? String
        if overlap && op == "household" {
            // The first caller wakes after the second has published .member but before it knows the name.
            overlap = false
            resume()
            try? await Task.sleep(for: .milliseconds(150))
        }
        if screen && op == "household" {
            // The next read can fail. Do not retain yesterday's personal projection.
            return Data(#"{"ok":false,"error":"storage","message":"Try again"}"#.utf8)
        }
        guard op == "status",
              var fields = try? JSONSerialization.jsonObject(with: reply) as? [String: Any] else { return reply }
        if unknown { fields["state"] = "future" }
        fields["family_screen"] = screen
        fields["role"] = child ? "child" : "grown_up"
        fields["adult"] = !child
        fields["access_revision"] = revision
        let captured = (try? JSONSerialization.data(withJSONObject: fields)) ?? reply
        if hold {
            hold = false
            await withCheckedContinuation { waiting = $0 }
        }
        return captured
    }
}

@MainActor
final class AccessChangeTests: XCTestCase {
    func testUnrecognizedStatusClosesThePersonalScreenAndRetriesOnTheSameStore() async throws {
        let tablet = ChangingTablet()
        let store = HomeStore(runner: tablet, preview: true)
        await store.refresh()
        XCTAssertEqual(store.phase, .member)
        let before = store.accessGeneration
        store.listDraft("private").text = "For Jo"
        await tablet.setUnknown(true)
        await store.refresh()
        XCTAssertEqual(store.phase, .failed(.status))
        XCTAssertGreaterThan(store.accessGeneration, before)
        XCTAssertNil(store.status)
        XCTAssertNil(store.household)
        XCTAssertFalse(store.hasHomeLists)
        XCTAssertTrue(store.listDraft("private").text.isEmpty)
        do {
            try await store.change { _ in XCTFail("A private action ran before a valid status") }
            XCTFail("A missing membership allowed a save")
        } catch is CancellationError {}
        await tablet.setUnknown(false)
        await tablet.set(screen: false, child: true)
        await store.reopenIfFailed()
        XCTAssertEqual(store.phase, .member)
        XCTAssertTrue(store.isChildsDevice)
        XCTAssertTrue(store.hasHomeLists)
        XCTAssertTrue(store.listDraft("private").text.isEmpty)
    }

    func testStatusAndUpgradeOnlyOfferRetry() {
        for code in ["schema_too_new", "rules_version_lower"] {
            XCTAssertEqual(OpeningFailure(OpenError.Failed(code: code, reason: "keys")), .update)
        }
        for code in ["keys", "storage", "unknown", "schema_too_new"] {
            XCTAssertFalse(OpeningFailure(OpenError.Failed(code: code, reason: "damaged_store")).offersReset)
        }
        XCTAssertFalse(OpeningFailure.status.offersReset)
        XCTAssertTrue(OpeningFailure.damaged.offersReset)
        XCTAssertTrue(OpeningFailure.incomplete.offersReset)
        XCTAssertEqual(OpeningFailure.status.words(device: "iPad").heading, "Homefellow couldn't check this iPad.")
    }


    func testUnchangedRefreshRetainsDraftButSwitchPurgesItBeforeTheNextRead() async throws {
        let tablet = ChangingTablet()
        let store = HomeStore(runner: tablet, preview: true)
        await store.refresh()
        XCTAssertTrue(store.hasHomeLists)
        XCTAssertFalse(store.lists.people.isEmpty)
        store.listDraft("personal").text = "A surprise"
        await store.refresh()
        XCTAssertEqual(store.listDraft("personal").text, "A surprise")
        await tablet.set(screen: true)
        await store.refresh()
        XCTAssertTrue(store.listDraft("personal").text.isEmpty)
        XCTAssertNil(store.household)
        XCTAssertFalse(store.hasHomeLists)
        XCTAssertTrue(store.lists.people.isEmpty)
        XCTAssertTrue(store.todayTodos.isEmpty)
        await tablet.set(screen: false)
        await store.refresh()
        XCTAssertTrue(store.hasHomeLists)
        XCTAssertTrue(store.listDraft("personal").text.isEmpty)
        store.listDraft("personal").text = "Adult"
        await tablet.set(screen: false, child: true)
        await store.refresh()
        XCTAssertTrue(store.listDraft("personal").text.isEmpty)
        store.listDraft("personal").text = "Before the round"
        await tablet.set(screen: false, child: true, revision: "off-and-on")
        await store.refresh()
        XCTAssertTrue(store.listDraft("personal").text.isEmpty)
    }

    func testLaunchWaitsForTheRefreshThatReplacedItBeforeRoutingInvites() async throws {
        let tablet = ChangingTablet()
        let store = HomeStore(runner: tablet, preview: true)
        await tablet.holdNextStatus()
        let launch = Task {
            await store.refresh()
            return store.household?.name
        }
        try await tablet.untilWaiting()
        await tablet.resumeStatusDuringHousehold()
        await store.refresh()
        let nameAtLaunch = await launch.value
        XCTAssertEqual(nameAtLaunch, "The Riveras")
    }

    func testLateRefreshCannotReopenAPersonalLayout() async throws {
        let tablet = ChangingTablet()
        let store = HomeStore(runner: tablet, preview: true)
        await store.refresh()
        await tablet.holdNextStatus()
        let old = Task { await store.refresh() }
        try await tablet.untilWaiting()
        await tablet.set(screen: true)
        await store.refresh()
        await tablet.resume()
        await old.value
        XCTAssertEqual(store.status?.onFamilyScreen, true)
        XCTAssertFalse(store.hasHomeLists)
    }

    func testLatePersonalResultIsDiscardedAcrossTheSwitch() async throws {
        let tablet = ChangingTablet()
        let store = HomeStore(runner: tablet, preview: true)
        await store.refresh()
        await tablet.holdNextStatus()
        let old = Task { try await store.read { try await $0.status() } }
        try await tablet.untilWaiting()
        await tablet.set(screen: true)
        await store.refresh()
        await tablet.resume()
        do {
            _ = try await old.value
            XCTFail("A callback from the personal view crossed the layout change")
        } catch is CancellationError {}
    }

    func testSwitchRetiresPendingActionsAndNotificationReplies() async throws {
        let tablet = ChangingTablet()
        let store = HomeStore(runner: tablet, preview: true)
        await store.refresh()
        var resets = 0
        store.accessDidChange = { resets += 1 }
        let revision = try XCTUnwrap(store.status?.accessRevision)
        XCTAssertTrue(Reminders.accepts(revision, status: store.status))
        XCTAssertFalse(Reminders.accepts(nil, status: store.status))
        await store.refresh()
        XCTAssertEqual(resets, 0)
        var confirmed = false
        await tablet.holdNextStatus()
        let old = Task {
            try await store.change(afterSave: { confirmed = true }) { try await $0.status() }
        }
        try await tablet.untilWaiting()
        await tablet.set(screen: true)
        await store.refresh()
        await tablet.resume()
        do {
            _ = try await old.value
            XCTFail("Stale editor must not receive a success")
        } catch is CancellationError {}
        XCTAssertFalse(confirmed)
        XCTAssertEqual(resets, 1)
        XCTAssertFalse(Reminders.accepts(revision, status: store.status))
        await tablet.set(screen: false, revision: "returned")
        await store.refresh()
        XCTAssertEqual(resets, 2)
        XCTAssertFalse(Reminders.accepts(revision, status: store.status))
        XCTAssertTrue(Reminders.accepts("returned", status: store.status))
    }

    #if canImport(UIKit)
    #if DEBUG
    func testPreviewPageWaitsForItsIdAndOpensOnlyOnce() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        let router = Router()
        let previous = HomeDebug.openName
        defer { HomeDebug.openName = previous }
        router.go(to: "page-biscuit")
        HomeDebug.openRequestedPage(in: store, router: router)
        XCTAssertTrue(router.homePath.isEmpty)
        XCTAssertEqual(HomeDebug.openName, "Biscuit")

        await store.refresh()
        let item = try XCTUnwrap(store.everyone.first { $0.name == "Biscuit" })
        HomeDebug.openRequestedPage(in: store, router: router)
        XCTAssertEqual(router.homePath, [.page(item.id)])
        XCTAssertNil(HomeDebug.openName)
        router.homePath = []
        HomeDebug.openRequestedPage(in: store, router: router)
        XCTAssertTrue(router.homePath.isEmpty)
    }
    #endif

    func testLaunchWaitsForTodayOnlyWhileItIsTheDestination() {
        let router = Router()
        XCTAssertTrue(LaunchHold.waits(for: router, todayLoaded: false))
        XCTAssertFalse(LaunchHold.waits(for: router, todayLoaded: true))
        router.sheet = .settings
        XCTAssertFalse(LaunchHold.waits(for: router, todayLoaded: false))
        router.sheet = nil
        router.todayPath = [.page("oven")]
        XCTAssertFalse(LaunchHold.waits(for: router, todayLoaded: false))
        router.todayPath = []
        router.place = .home
        XCTAssertFalse(LaunchHold.waits(for: router, todayLoaded: false))
    }

    func testOnlyTheNewMergeNoteReachesTheReplacementRouter() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        let app = AppModel(store: store)
        await store.refresh()
        let original = try XCTUnwrap(store.me)
        let twin = try await store.change {
            try await $0.addEntity(NewEntity(name: "Sam", fields: .person(PersonFields(role: .set("adult")))))
        }
        let previous = app.router
        previous.show("Private action", undo: { XCTFail("The old note survived") })
        var restored = 0
        try await store.mergePeople(original, into: twin.id, message: "Combined") { restored += 1 }
        XCTAssertFalse(previous === app.router)
        XCTAssertEqual(app.router.note?.text, "Combined")
        XCTAssertEqual(store.me, twin.id)
        let undo = try XCTUnwrap(app.router.note?.undo)
        await undo()
        XCTAssertEqual(restored, 1)
        XCTAssertNil(app.router.note)
        XCTAssertEqual(store.me, original)
        await undo()
        XCTAssertEqual(restored, 1)
    }

    func testTabletBackStackUndoAndOldScreenWriterCannotSurviveTheRoundTrip() async throws {
        let tablet = ChangingTablet()
        let store = HomeStore(runner: tablet, preview: true)
        let app = AppModel(store: store)
        await store.refresh()
        let old = app.router
        let person = try XCTUnwrap(store.lists.people.first?.id)
        let cached = try await store.read { [today = store.today] in try await $0.entityPage(person, today: today) }
        PageReadAhead.keep(cached)
        defer { PageReadAhead.remove([person]) }
        XCTAssertNotNil(PageReadAhead.page(person))
        old.openApp(.lists, detail: [.list(ListRoute(id: "personal"))])
        old.sheet = .settings
        old.show("Private list changed", undo: { XCTFail("Retired undo ran") })
        await tablet.set(screen: true)
        await store.refresh()
        XCTAssertFalse(old === app.router)
        XCTAssertNil(PageReadAhead.page(person), "The previous person's detail survived replacement of the tab view")
        XCTAssertTrue(app.router.morePaths.isEmpty)
        XCTAssertNil(app.router.sheet)
        XCTAssertNil(app.router.note)
        let screen = ScreenHousehold(store: store)
        let previous = ScreenModel.shared
        previous.list = "shopping"
        previous.show("Ticked", undo: { XCTFail("Retired screen undo ran") })
        await tablet.set(screen: false)
        await store.refresh()
        XCTAssertTrue(app.router.morePaths.isEmpty)
        XCTAssertNil(app.router.note)
        XCTAssertNil(previous.toast)
        XCTAssertNil(previous.list)
        XCTAssertFalse(previous === ScreenModel.shared)
        do {
            try await screen.addItems(["Stale"], to: "shopping")
            XCTFail("An old screen action escaped to the personal layout")
        } catch is CancellationError {}
    }
    #endif
}
