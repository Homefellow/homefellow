import Foundation
import UserNotifications
import XCTest
@testable import Homefellow

/// Opt in with HF_TEST_MAILBOX on a loopback test server. Both copies run the
/// platform's real UniFFI bindings, with disposable keys and private folders.
final class DevicePairTests: XCTestCase {
    @MainActor
    func testPendingRemindersMatchTheInstantAndTheCurrentPerson() async throws {
        let tomorrow = Day.today(in: .gmt).adding(days: 2)
        let key = String(repeating: "a", count: 64)
        func request(_ wall: String, owner: String = "Sam") throws -> UNNotificationRequest {
            let at = try XCTUnwrap(WallTime(wall))
            let n = PlannedNotification(id: "todo-riveras", todo: String(key.prefix(32)), revision: key,
                                        repeats: false, title: "Pack pears", why: "due", due: at.day,
                                        at: at, timeZone: "America/Chicago")
            return try Reminders.request(n, access: owner)
        }
        for (wall, utcHour) in [("2027-03-14T02:30", 8), ("2027-11-07T01:30", 6)] {
            let trigger = try XCTUnwrap(try request(wall).trigger as? UNCalendarNotificationTrigger)
            XCTAssertEqual(trigger.dateComponents.hour, utcHour)
            XCTAssertEqual(trigger.dateComponents.minute, 30)
            XCTAssertEqual(trigger.dateComponents.timeZone, .gmt)
        }
        let first = try request("\(tomorrow)T08:00")
        let latest = try request("\(tomorrow)T10:00")
        let other = try request("\(tomorrow)T10:00", owner: "Jo")
        XCTAssertFalse(Reminders.installed([latest], cancel: [], pending: [first]))
        XCTAssertFalse(Reminders.installed([latest], cancel: [], pending: [other]))
        XCTAssertFalse(Reminders.installed([latest], cancel: [], pending: []))
        XCTAssertFalse(Reminders.installed([], cancel: [latest.identifier], pending: [latest]))
        XCTAssertTrue(Reminders.installed([latest], cancel: [], pending: [latest]))
        for malformed in [#"{"schedule":[],"cancel":[]}"#,
                          #"{"version":"bad","schedule":[],"cancel":[]}"#,
                          #"{"version":"\#(key)","schedule":[],"cancel":["a","a"]}"#] {
            XCTAssertThrowsError(try CoreJSON.decoder.decode(NotifyPlan.self, from: Data(malformed.utf8)))
        }
        #if targetEnvironment(simulator)
        // Only the disposable simulator created by apple_tests.py gets authorization.
        guard ProcessInfo.processInfo.environment["HF_DISPOSABLE_NOTIFICATIONS"] == "1" else { return }
        let center = UNUserNotificationCenter.current()
        let granted = try await center.requestAuthorization(options: [.alert, .provisional])
        XCTAssertTrue(granted)
        defer { center.removePendingNotificationRequests(withIdentifiers: [first.identifier]) }
        for request in [first, latest] {
            try await center.add(request)
            let pending = await center.pendingNotificationRequests()
            XCTAssertTrue(Reminders.installed([request], cancel: [], pending: pending))
        }
        center.removePendingNotificationRequests(withIdentifiers: [latest.identifier])
        let remaining = await center.pendingNotificationRequests()
        XCTAssertTrue(Reminders.installed([], cancel: [latest.identifier], pending: remaining))
        print("Verified simulator notification center replacement and cancellation")
        #endif
    }

    func testInterruptedResetKeepsTheGateClosedUntilLocalKeysAreGone() throws {
        for code in ["keys", "storage", "schema_too_new", "rules_version_lower", "unknown"] {
            let problem = OpeningFailure(OpenError.Failed(code: code, reason: "damaged_keys"))
            XCTAssertFalse(problem.offersReset)
        }
        for code in ["damaged_keys", "damaged_store"] {
            XCTAssertTrue(OpeningFailure(OpenError.Failed(code: code, reason: "keys")).offersReset)
        }
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: folder) }
        for name in ["household", "setup-photos", "setup-draft.json", "setup-photos-waiting.json",
                     "resting-photos", "Models", "independent.hfbackup"] {
            try Data([1]).write(to: folder.appendingPathComponent(name))
        }
        let files = HouseholdFiles(root: folder)
        XCTAssertFalse(try files.waitingForReset())
        XCTAssertThrowsError(try files.reset(deleteDeviceKeys: { throw CocoaError(.fileWriteNoPermission) },
                                             clearPreferences: { XCTFail("Incomplete reset") }))
        let restart = HouseholdFiles(root: folder)
        XCTAssertTrue(try restart.waitingForReset())
        var steps: [String] = []
        try restart.reset(deleteDeviceKeys: { steps.append("local") }, clearPreferences: { steps.append("preferences") })
        XCTAssertEqual(steps, ["local", "preferences"])
        XCTAssertFalse(try files.waitingForReset())
        XCTAssertEqual(try FileManager.default.contentsOfDirectory(atPath: folder.path).sorted(),
                       ["Models", "independent.hfbackup"])
    }

    func testRetiredQueuesWaitForChangesAndRefuseAnOldView() async throws {
        try await checkQueues(transfer: false)
    }

    func testEditsCanReachRustWhileTransferringAndCloseWaitsForBoth() async throws {
        XCTAssertTrue(isTransfer(name: "sync"))
        XCTAssertTrue(isTransfer(name: "send_files"))
        XCTAssertFalse(isTransfer(name: "save_service"))
        try await checkQueues(transfer: true)
    }

    private func checkQueues(transfer: Bool) async throws {
        let queues = CoreQueues("Sam")
        let started = expectation(description: "Native call started")
        let finish = DispatchSemaphore(value: 0)
        let held = Task {
            await queues.run(read: false, transfer: transfer) { name in
                started.fulfill()
                guard finish.wait(timeout: .now() + 10) == .success else { return Data() }
                return Data(name.utf8)
            }
        }
        defer { finish.signal() }
        await fulfillment(of: [started], timeout: 5)
        let concurrent = await queues.run(read: true) { Data($0.utf8) }
        XCTAssertEqual(concurrent, Data("Sam".utf8))
        if transfer {
            let edit = await queues.run(read: false) { Data($0.utf8) }
            XCTAssertEqual(edit, concurrent)
        }
        let closing = Task { await queues.close() }
        let deadline = ContinuousClock.now + .seconds(5)
        var reply = concurrent
        while reply == concurrent, ContinuousClock.now < deadline {
            reply = await queues.run(read: true) { Data($0.utf8) }
        }
        let result = try XCTUnwrap(JSONSerialization.jsonObject(with: reply) as? [String: Any])
        XCTAssertEqual(result["error"] as? String, "record_changed")
        finish.signal()
        await closing.value
        let final = await held.value
        XCTAssertEqual(final, concurrent)
        await queues.close()
        let late = await queues.run(read: false) { _ in XCTFail("Closed handle"); return Data() }
        XCTAssertEqual(late, reply)
    }

    private func mailboxAddress(forSetup: Bool = false) throws -> String {
        let environment = ProcessInfo.processInfo.environment
        guard let primary = environment["HF_TEST_MAILBOX"] else {
            throw XCTSkip("Set HF_TEST_MAILBOX to run the two-device checks.")
        }
        // The setup scenarios each found a household. Keep them independent
        // of the pair fixtures when running the whole suite on local servers.
        let mailbox = forSetup ? environment["HF_TEST_SETUP_MAILBOX"] ?? primary : primary
        return try loopbackMailbox(mailbox)
    }

    private func loopbackMailbox(_ mailbox: String) throws -> String {
        let url = try XCTUnwrap(URL(string: mailbox))
        guard url.scheme == "http", url.host == "localhost", url.port != nil,
              url.user == nil, url.password == nil, url.path.isEmpty else {
            throw URLError(.unsupportedURL)
        }
        return mailbox
    }

    @MainActor
    func testTheDraftPicksAppsOnTheFirstAdmissionOnly() async throws {
        let mailbox = try mailboxAddress(forSetup: true)
        for children in [false, true] {
            let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
            defer { try? FileManager.default.removeItem(at: root) }
            let store = HomeStore(runner: try TempRustRunner(folder: root), preview: true)
            defer { store.finishSetup() }
            var draft = SetupDraft()
            draft.nameHousehold("The Riveras")
            draft.addMe("Sam")
            for name in children ? ["Jo", "Eli"] : ["Jo"] {
                draft.addPerson(name)
                let person = try XCTUnwrap(draft.cast.last)
                draft.setRole(person.id, name == "Eli" ? "child" : "adult")
            }
            try await SetupApply.run(draft, store: store, mailbox: mailbox) { draft.applied = $0 }
            let initial = try await store.read { try await $0.household() }
            XCTAssertTrue(initial.listsEnabled)
            XCTAssertEqual(initial.choresEnabled, children)
            XCTAssertFalse(initial.contactsEnabled)
            XCTAssertFalse(initial.photosEnabled)
            XCTAssertEqual(initial.canManageApps, true)
            XCTAssertEqual(initial.surface(.contacts), .personal)
            XCTAssertEqual(initial.surface(.lists), .personal)
            let firstIDs = draft.applied
            XCTAssertEqual(firstIDs.count, children ? 3 : 2)
            await store.refresh()
            let camping = try await store.change { try await $0.addList(name: "Camping", icon: nil) }
            store.isReadOnly = true
            do {
                try await store.changeApp(.lists, enabled: false)
                XCTFail("Read-only confirmation changed the household")
            } catch let error as CoreRefusal { XCTAssertEqual(error.code, .notThere) }
            store.isReadOnly = false
            XCTAssertTrue(store.listsEnabled)
            try await store.changeApp(.lists, enabled: false)
            XCTAssertFalse(store.listsEnabled)
            do {
                _ = try await store.read { try await $0.familyList(camping.id) }
                XCTFail("Disabled list opened")
            } catch let error as CoreRefusal { XCTAssertEqual(error.code, .notThere) }
            try await SetupApply.run(draft, store: store, mailbox: mailbox) { draft.applied = $0 }
            let resumed = try await store.read { try await $0.household() }
            XCTAssertFalse(resumed.listsEnabled)
            XCTAssertEqual(resumed.choresEnabled, children)
            XCTAssertEqual(firstIDs, draft.applied)
            try await store.changeApp(.lists, enabled: true)
            let restored = try await store.read { try await $0.familyList(camping.id) }
            XCTAssertEqual(restored.id, camping.id)
            let people = try await store.read { try await $0.homeLists().people }
            XCTAssertEqual(Set(people.map(\.id)), Set(firstIDs.values))
        }
    }

    @MainActor
    func testMergingMyOwnPageRefreshesTheDeviceAndUndoUsesTheSurvivingPage() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root)
        let store = HomeStore(runner: sam.runner, preview: true)
        await store.refresh()
        let original = try XCTUnwrap(store.me)
        let initialRevision = try XCTUnwrap(store.status?.accessRevision)
        let newSam = try await store.change {
            try await $0.addEntity(NewEntity(name: "Sam", fields: .person(PersonFields(role: .set("adult")))))
        }
        var undo: (@MainActor () async -> Void)?
        var resets = 0
        store.accessDidChange = { resets += 1; undo = nil }
        store.showMergeUndo = { _, action in undo = action }
        store.listDraft("private").text = "Private"
        var restored = 0
        try await store.mergePeople(original, into: newSam.id, message: "Combined") { restored += 1 }
        XCTAssertEqual(resets, 1)
        XCTAssertEqual(store.me, newSam.id)
        XCTAssertTrue(store.listDraft("private").text.isEmpty)
        let action = try XCTUnwrap(undo)
        try await deliver(sam, to: jo)
        let merged = try await jo.homeLists().people.filter { $0.name == "Sam" }
        XCTAssertEqual(merged.map(\.id), [newSam.id])
        await action()
        XCTAssertEqual(resets, 2)
        XCTAssertEqual(restored, 1)
        XCTAssertEqual(store.me, original)
        XCTAssertNotEqual(try XCTUnwrap(store.status?.accessRevision), initialRevision)
        XCTAssertNil(undo)
        try await deliver(sam, to: jo)
        let separate = try await jo.homeLists().people.filter { $0.name == "Sam" }
        XCTAssertEqual(Set(separate.map(\.id)), Set([original, newSam.id]))
        await action()
        XCTAssertEqual(restored, 1)
        try await store.mergePeople(newSam.id, into: original, message: "Combined")
        XCTAssertEqual(resets, 2)
        XCTAssertNotNil(undo)
        XCTAssertEqual(store.me, original)
    }

    func testBackupCoverageMatchesTheOtherMembersRestore() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root, setupMailbox: true)
        let words = try await sam.recoveryWords()
        // Catch Jo up on the member list before either grocery item exists.
        try await deliver(sam, to: jo)
        _ = try await sam.addListItems(["Pears"], to: nil)
        _ = try await sam.sync()
        _ = try await sam.addListItems(["Blueberries"], to: nil)
        let first = root.appendingPathComponent("early.hfbackup")
        let second = root.appendingPathComponent("late.hfbackup")
        let early = try await sam.writeBackup(path: first)
        XCTAssertEqual(early.coverage?.unconfirmed, 1)
        XCTAssertEqual(early.coverage?.ready, false)
        XCTAssertEqual(try Backups.digest(first), early.sha256)
        _ = try await jo.loadBackup(path: first, words: words)
        let pears = try await jo.familyList()
        XCTAssertEqual(pears.toGet.map(\.text), ["Pears"])
        _ = try await sam.sync()
        let late = try await sam.writeBackup(path: second)
        XCTAssertEqual(late.coverage?.ready, true)
        XCTAssertGreaterThan(late.position, early.position)
        _ = try await jo.loadBackup(path: second, words: words)
        let both = try await jo.familyList()
        XCTAssertEqual(both.toGet.map(\.text).sorted(), ["Blueberries", "Pears"])
    }

    func testSaveDuringMailboxWait() async throws {
        guard let address = ProcessInfo.processInfo.environment["HF_HELD_MAILBOX"] else {
            throw XCTSkip("Use the installed test driver for a held mailbox reply.")
        }
        let mailbox = try loopbackMailbox(address)
        // The fixture listens on IPv4 loopback. Keep its control requests on
        // that interface and separate from the app's shared session.
        let port = try XCTUnwrap(URL(string: mailbox)?.port)
        let control = URLSession(configuration: .ephemeral)
        defer { control.invalidateAndCancel() }
        func signal(_ action: String, timeout: TimeInterval = 15) async throws {
            let url = try XCTUnwrap(URL(string: "http://127.0.0.1:\(port)/\(action)"))
            var request = URLRequest(url: url, timeoutInterval: timeout)
            request.httpMethod = "POST"
            let (_, response) = try await control.data(for: request)
            XCTAssertEqual((response as? HTTPURLResponse)?.statusCode, 200, action)
        }
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root, heldMailbox: mailbox)
        var delivery = TodoDelivery()
        _ = try await delivery.request(NewTodo(title: "Pears")).save(sam)
        // Allow a cold simulator to start networking before the timed send.
        // The fixture still expires a held reply after ten seconds.
        try await signal("arm", timeout: 45)
        let sending = Task { try await sam.sync() }
        try await signal("held")
        let request = delivery.request(NewTodo(title: "Bread"))
        let made = try await request.save(sam)
        try await signal("release")
        _ = try await sending.value
        let retry = try await request.save(sam)
        XCTAssertEqual(made.entry, retry.entry)
        try await deliver(sam, to: jo)
        let received = try await jo.todo(made.id, today: Day.today(in: .gmt))
        XCTAssertEqual(received.title, "Bread")
    }

    @MainActor
    func testMovingOutRechecksTheDeviceAndReturnsTheRestorableCode() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, status) = try await makePair(in: root)
        let store = HomeStore(runner: sam.runner, preview: true)
        await store.refresh()
        let owner = try XCTUnwrap(store.me)
        let leaving = try XCTUnwrap(status.person)
        let before = try await sam.recoveryWords()
        let devices = try await sam.devices()
        let review = MoveOutReview(person: leaving, devices: devices, checked: [status.device])
        _ = try await jo.setDevicePerson(owner, newName: nil, change: true)
        try await deliver(jo, to: sam)
        do {
            _ = try await review.finish(in: store)
            XCTFail("Jo's former phone must stay with Sam")
        } catch let refusal as CoreRefusal { XCTAssertEqual(refusal.code, .recordChanged) }
        let unchanged = try await sam.recoveryWords()
        XCTAssertTrue(before != nil && before == unchanged)
        _ = try await jo.setDevicePerson(leaving, newName: nil, change: true)
        try await deliver(jo, to: sam)
        let reviewed = MoveOutReview(person: leaving, devices: try await sam.devices(), checked: [status.device])
        let final = try await reviewed.finish(in: store)
        let current = try await sam.recoveryWords()
        XCTAssertTrue(current == final && current != before)
        _ = try await sam.sync()
        _ = try await jo.sync()
        let removed = try await jo.status()
        XCTAssertEqual(removed.state, .removed)
        let replacement = Core(runner: try TempRustRunner(folder: root.appendingPathComponent("Replacement")))
        _ = try await replacement.recover(mailbox: mailboxAddress(), words: final, person: owner,
                                          newName: nil, deviceName: "Sam’s replacement")
        try await deliver(sam, to: replacement)
        let recovered = try await replacement.status()
        XCTAssertEqual(recovered.household, status.household)
        XCTAssertEqual(recovered.person, owner)
        let restoredDevices = try await replacement.devices()
        XCTAssertTrue(restoredDevices.contains { $0.device == status.device && $0.removedAt != nil })
        let people = try await replacement.homeLists().people
        XCTAssertEqual(people.first { $0.id == leaving }?.livesHere, false)
    }

    private func makePair(in root: URL, setupMailbox: Bool = false, heldMailbox: String? = nil) async throws -> (Core, Core, DeviceStatus) {
        let mailbox = try heldMailbox ?? mailboxAddress(forSetup: setupMailbox)
        let sam = Core(runner: try TempRustRunner(folder: root.appendingPathComponent("Sam")))
        let jo = Core(runner: try TempRustRunner(folder: root.appendingPathComponent("Jo")))
        _ = try await sam.startHousehold(mailbox: mailbox, household: "The Riveras", yourName: "Sam",
                                        deviceName: "Sam’s phone", timeZone: "America/Chicago", weekStarts: "sunday",
                                        setupChildren: false)
        let initial = try await sam.household()
        XCTAssertTrue(initial.listsEnabled)
        XCTAssertFalse(initial.choresEnabled)
        _ = try await sam.sync()
        let invite = try await sam.invite(adult: true)
        let status = try await jo.join(invite: invite, person: nil, newName: "Jo", deviceName: "Jo’s phone")
        try await deliver(jo, to: sam)
        let joined = try await jo.household()
        XCTAssertTrue(joined.listsEnabled)
        XCTAssertFalse(joined.choresEnabled)
        return (sam, jo, status)
    }

    private func deliver(_ first: Core, to second: Core) async throws {
        _ = try await first.sync()
        _ = try await second.sync()
    }

    @MainActor
    func testGroceryDraftPreservesCreditAcrossSyncAndUndo() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, status) = try await makePair(in: root, setupMailbox: true)
        let author = try XCTUnwrap(status.person)
        let words = "Rivera picnic apples and pears"

        #if os(iOS)
        try await TodayMountedTests.submitGroceryDraft(runner: jo.runner, revised: words)
        #else
        let store = HomeStore(runner: jo.runner, preview: true)
        await store.refresh()
        let groceries = try await jo.familyList()
        let draft = store.listDraft(groceries.id)
        draft.text = words
        try await store.saveItem(XCTUnwrap(draft.take()), from: draft)
        #endif
        let local = try await jo.familyList()
        XCTAssertEqual(local.toGet.map(\.text), [words])
        let item = try XCTUnwrap(local.toGet.first)
        XCTAssertEqual(item.added?.person, author)
        let offline = try await sam.familyList()
        XCTAssertTrue(offline.toGet.isEmpty)

        // Delivery, including a second round, preserves the original item and author.
        try await deliver(jo, to: sam)
        try await deliver(jo, to: sam)
        let received = try await sam.familyList()
        XCTAssertEqual(received.toGet, [item])

        let tick = try await sam.tickListItem(item.id, ticked: true)
        try await deliver(sam, to: jo)
        let checked = try await jo.familyList()
        XCTAssertEqual(checked.ticked.map(\.id), [item.id])
        try await sam.undo(XCTUnwrap(tick.entry))
        try await deliver(sam, to: jo)
        let restored = try await jo.familyList()
        XCTAssertTrue(restored.ticked.isEmpty)
        XCTAssertEqual(restored.toGet, [item])
    }

    func testSpentChoreStarsStaySpentAcrossChildMergeAndUndo() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root, setupMailbox: true)

        // Mirror tools/harness/stars.json without bundling a fixture in either app.
        let day = try XCTUnwrap(Day("2026-12-02"))
        let amount = 3
        _ = try await sam.setHouseholdApp(.chores, enabled: true)
        let nora = NewEntity(name: "Nora", fields: .person(PersonFields(role: .set("child"))))
        let first = try await sam.addEntity(nora).id
        let kept = try await sam.addEntity(nora).id
        let dishes = try await sam.addChore(NewChore(title: "Dishes", icon: nil, days: 127, stars: amount, forWhom: [first]))
        let movie = try await sam.addReward(NewReward(title: "Movie", icon: nil, stars: amount, child: first))
        _ = try await sam.addReward(NewReward(title: "Family walk", icon: nil, stars: amount * 2, child: nil))

        let chart = try await sam.chores(on: day)
        let chore = try XCTUnwrap(chart.children.first { $0.child == first }?.chores.first)
        let tick = try await sam.tickChore(chore.target, child: first, on: day)
        let original = try XCTUnwrap(tick.entry)
        let earned = try await sam.chores(on: day)
        let row = try XCTUnwrap(earned.children.first { $0.child == first })
        let review = try XCTUnwrap(row.goal)
        XCTAssertEqual(row.stars, amount)
        XCTAssertEqual(review.have, amount)
        XCTAssertTrue(review.reached)
        _ = try await sam.giveReward(review.target, on: day)

        func checkSpent(_ board: ChoresDay, child: RowID, entry: EntryID) throws {
            let current = try XCTUnwrap(board.children.first { $0.child == child })
            XCTAssertEqual(current.stars, 0)
            XCTAssertEqual(current.goal?.reward, movie.id)
            XCTAssertEqual(current.goal?.child, child)
            XCTAssertEqual(current.goal?.have, 0)
            XCTAssertEqual(current.goal?.reached, false)
            XCTAssertEqual(current.chores.first?.chore, dishes.id)
            XCTAssertEqual(current.chores.first?.done?.entry, entry)
            XCTAssertEqual(board.family?.have, amount)
        }

        let spent = try await sam.chores(on: day)
        try checkSpent(spent, child: first, entry: original)
        try await deliver(sam, to: jo)
        let received = try await jo.chores(on: day)
        XCTAssertEqual(received, spent)

        let request = CoreRequest<PeopleMerged>.mergePeople(from: first, into: kept)
        let move = try await jo.perform(request)
        XCTAssertEqual(move.id, kept)
        // Only the underlying save receipt exposes the repeated flag.
        let retry: Done = try await jo.call(request.command)
        XCTAssertEqual(retry.repeated, true)
        XCTAssertEqual(retry.entry, move.entry)
        let merged = try await jo.chores(on: day)
        XCTAssertEqual(merged.children.map(\.child), [kept])
        try checkSpent(merged, child: kept, entry: move.entry)
        let unsynced = try await sam.chores(on: day)
        XCTAssertEqual(unsynced, spent)

        try await deliver(jo, to: sam)
        let before = try await sam.chores(on: day)
        XCTAssertEqual(before, merged)
        do {
            _ = try await sam.giveReward(review.target, on: day)
            XCTFail("The old reward approval should have been refused")
        } catch let refusal as CoreRefusal { XCTAssertEqual(refusal.code, .recordChanged) }
        let after = try await sam.chores(on: day)
        XCTAssertEqual(after, before)

        try await jo.undo(move.entry)
        try await deliver(jo, to: sam)
        let restored = try await jo.chores(on: day)
        XCTAssertEqual(Set(restored.children.map(\.child)), Set([first, kept]))
        try checkSpent(restored, child: first, entry: original)
        let synced = try await sam.chores(on: day)
        XCTAssertEqual(synced, restored)
    }

    /// The same family adds a dedicated shared tablet after restoring the personal one.
    private func checkKitchenTickAndReward(_ sam: Core, in root: URL) async throws {
        let kitchen = Core(runner: try TempRustRunner(folder: root.appendingPathComponent("Kitchen")))
        let invite = try await sam.invite(adult: false)
        let status: DeviceStatus = try await kitchen.call(Command(.join, saves: true, [
            "invite": invite, "shared": true, "device_name": "Kitchen", "device_type": "tablet",
        ]))
        XCTAssertEqual(status.role, "shared")
        try await deliver(kitchen, to: sam)
        let day = try XCTUnwrap(Day("2026-12-02"))
        _ = try await sam.setHouseholdApp(.chores, enabled: true)
        let nora = try await sam.addEntity(NewEntity(name: "Nora", fields: .person(PersonFields(role: .set("child"), livesHere: .set(true))))).id
        _ = try await sam.setDeviceSettings(status.device, DeviceSettingsChange(shared: true, chores: true))
        _ = try await sam.setScreenCode(status.device, code: "2468")
        _ = try await sam.addChore(NewChore(title: "Feed Biscuit", icon: "bowl", days: 127, stars: 1, forWhom: [nora]))
        let movie = NewReward(title: "Movie night", icon: "film", stars: 2, child: nora)
        _ = try await sam.addReward(movie)
        do {
            _ = try await sam.addReward(NewReward(title: "Picnic", icon: "park", stars: 3, child: nora))
            XCTFail("The slot was no longer empty")
        } catch let e as CoreRefusal { XCTAssertEqual(e.code, .recordChanged) }
        try await deliver(sam, to: kitchen)
        let mode = try await kitchen.deviceSettings()
        XCTAssertTrue(mode.shared)
        let first = try await kitchen.chores(on: day)
        let old = try XCTUnwrap(first.children.first?.chores.first)
        let edit = try await sam.chores(on: day)
        let setting = try XCTUnwrap(edit.chores.first)
        XCTAssertEqual(setting.target, old.target)
        _ = try await sam.changeChore(setting.target, ChoreChange(stars: 2))
        try await deliver(sam, to: kitchen)
        do {
            _ = try await kitchen.tickChore(old.target, child: nora, on: day, by: nora)
            XCTFail("A tap on the one-star chore cannot earn two")
        } catch let e as CoreRefusal { XCTAssertEqual(e.code, .recordChanged) }
        let board = try await kitchen.chores(on: day)
        let row = try XCTUnwrap(board.children.first?.chores.first)
        let earned = try await kitchen.tickChore(row.target, child: nora, on: day, by: nora)
        let duplicate = try await kitchen.tickChore(row.target, child: nora, on: day, by: nora)
        XCTAssertNil(duplicate.entry)
        try await deliver(kitchen, to: sam)
        let seen = try await sam.chores(on: day)
        let tick = try XCTUnwrap(seen.children.first?.chores.first?.done)
        XCTAssertEqual(tick.by, nora)
        XCTAssertEqual(tick.stars, 2)
        XCTAssertEqual(tick.entry, earned.entry)
        let reached = try XCTUnwrap(seen.children.first?.goal)
        XCTAssertTrue(reached.reached)
        do {
            _ = try await kitchen.giveReward(reached.target, on: day, code: "1111")
            XCTFail("Only a grown-up can give the reward")
        } catch let e as CoreRefusal { XCTAssertEqual(e.code, .wrongCode) }
        let given = try await sam.giveReward(reached.target, on: day)
        let next = try await sam.tickChore(row.target, child: nora, on: day.adding(days: 1))
        try await deliver(sam, to: kitchen)
        let again = try await kitchen.chores(on: day)
        XCTAssertEqual(again.children.first?.goal?.have, reached.have)
        XCTAssertNotEqual(again.children.first?.goal?.target, reached.target)
        do {
            _ = try await kitchen.giveReward(reached.target, on: day, code: "2468")
            XCTFail("A previous confirmation cannot spend the next round")
        } catch let e as CoreRefusal { XCTAssertEqual(e.code, .recordChanged) }
        try await sam.undo(XCTUnwrap(next.entry))
        try await sam.undo(XCTUnwrap(given.entry))
        _ = try await sam.takeBackStar(tick.id, entry: tick.entry)
        let second = try await sam.tickChore(row.target, child: nora, on: day)
        XCTAssertEqual(earned.id, second.id)
        XCTAssertNotEqual(earned.entry, second.entry)
        try await deliver(sam, to: kitchen)
        do {
            _ = try await kitchen.takeBackStar(tick.id, entry: tick.entry, code: "2468")
            XCTFail("A later tick reused the row")
        } catch let e as CoreRefusal { XCTAssertEqual(e.code, .recordChanged) }
        let final = try await kitchen.chores(on: day)
        XCTAssertEqual(final.children.first?.chores.first?.done?.entry, second.entry)
        XCTAssertEqual(final.children.first?.goal?.have, 2)
    }

    private func checkSpeechOnDevice(_ sam: Core, _ jo: Core) async throws {
        var settings = VoiceSettings.defaults
        settings.readAloud = .off
        let kept = try await sam.setVoiceSettings(settings)
        XCTAssertEqual(kept.readAloud, .off)
        let first = "**Biscuit** was groomed March 12. Next due"
        let start = try await sam.voicePrepareSpoken(first, finish: false)
        let end = try await sam.voicePrepareSpoken(first + " May 7.", previous: first)
        XCTAssertEqual(start.chunks, ["Biscuit was groomed March 12."])
        XCTAssertEqual(end.chunks, ["Next due May 7."])
        try await deliver(sam, to: jo)
        let other = try await jo.voiceSettings()
        XCTAssertEqual(other.readAloud, VoiceSettings.defaults.readAloud)
        let reset = try await sam.setVoiceSettings(nil)
        XCTAssertEqual(reset.readAloud, other.readAloud)
    }

    func testAnAskModelStaysOnItsDeviceAndCannotReplaceALaterChoice() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root)
        let first = AskModelChoice.onDevice(file: "First.gguf", thinking: .short)
        let second = AskModelChoice.onDevice(file: "Second.gguf", thinking: .off)
        let saved = try await sam.setAskModel(first, replacing: nil)
        XCTAssertEqual(saved, first)
        try await sam.setAskModel(second, replacing: first)
        do {
            try await sam.setAskModel(nil, replacing: first)
            XCTFail("An earlier setting removed the new choice")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .recordChanged) }
        let mode = try await sam.setAskChangesPolicy(.autoAdd)
        XCTAssertEqual(mode.mode, .autoAdd)
        try await deliver(sam, to: jo)
        let local = try await sam.askModel()
        let other = try await jo.askModel()
        let policy = try await jo.askChangesPolicy()
        XCTAssertEqual(local, second)
        XCTAssertNil(other)
        XCTAssertEqual(policy.mode, .confirmAll)
        let cleared = try await sam.setAskModel(nil, replacing: second)
        XCTAssertNil(cleared)
        try await checkSpeechOnDevice(sam, jo)
    }

    func testReviewedAskItemsAfterReturningFromTheFamilyScreen() async throws {
        guard let raw = ProcessInfo.processInfo.environment["HF_TEST_ASK_PORT"], let port = UInt16(raw), port > 0 else {
            throw XCTSkip("Run with the loopback grocery model in tools/harness/ask_cards.py.")
        }
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root)
        _ = try await sam.setDeviceType("tablet")
        try await sam.setAskModel(.address(url: "http://localhost:\(port)", model: "scripted"))
        let today = try XCTUnwrap(Day("2026-11-24"))
        let earlier = try await sam.ask("Please add apples to Groceries.", in: nil)
        let turn = try await sam.ask("Please add apples to Groceries.", in: earlier.chat)
        let chat = turn.chat
        XCTAssertNotEqual(turn, earlier)
        do {
            _ = try await sam.askStop(earlier)
            XCTFail("A previous Stop reached the current question")
        } catch let failure as CoreRefusal {
            XCTAssertEqual(failure.code, .recordChanged)
        }
        func answer(_ turn: AskTurn) async throws -> ChatLine {
            for _ in 0..<800 {
                if case .done(let line) = try await sam.askStep(turn, today: today, modelsFolder: nil) {
                    return line
                }
                try await Task.sleep(for: .milliseconds(25))
            }
            throw URLError(.timedOut)
        }
        let line = try await answer(turn)
        let card = try XCTUnwrap(line.proposals?.first)
        var draft = try XCTUnwrap(AskCardDraft(card))
        let items = try XCTUnwrap(draft.fields.first)
        XCTAssertEqual(draft[items], "Apples")
        draft[items] = "Apples, Pears"
        let edit = try XCTUnwrap(draft.edit)
        let status = try await sam.status()
        let before = Core(runner: sam.runner, accessRevision: try XCTUnwrap(status.accessRevision))
        _ = try await sam.setDeviceSettings(status.device, DeviceSettingsChange(familyScreen: true))
        _ = try await sam.setDeviceSettings(status.device, DeviceSettingsChange(familyScreen: false))
        do {
            _ = try await before.askConfirmProposal(chat: chat, message: line.id, proposal: card.id, today: today, payload: edit)
            XCTFail("A personal confirmation survived two access changes")
        } catch let refusal as CoreRefusal {
            XCTAssertEqual(refusal.code, .recordChanged)
        }
        let groceries = try await sam.familyList()
        XCTAssertTrue(groceries.toGet.isEmpty)
        let current = try await sam.status()
        let restored = Core(runner: sam.runner, accessRevision: try XCTUnwrap(current.accessRevision))
        let review = try await restored.askChat(chat)
        XCTAssertEqual(review.lines.last?.proposals?.first, card)
        let saved = try await restored.askConfirmProposal(
            chat: chat, message: line.id, proposal: card.id, today: today, payload: edit
        )
        XCTAssertNotNil(saved.status.appliedEntryId)
        try await deliver(sam, to: jo)
        let remote = try await jo.familyList()
        XCTAssertEqual(remote.toGet.map(\.text).sorted(), ["Apples", "Pears"])
        let chats = try await jo.askChats()
        XCTAssertTrue(chats.isEmpty)
        let reversed = try await restored.askUndoProposal(chat: chat, message: line.id, proposal: card.id)
        XCTAssertEqual(reversed.status, .undone)
        try await deliver(sam, to: jo)
        let empty = try await jo.familyList()
        XCTAssertTrue(empty.toGet.isEmpty)

        // A plausible time from the model must wait for review even after Auto Add.
        let policy = try await restored.setAskChangesPolicy(.autoAdd)
        XCTAssertTrue(policy.mode.detail.contains("Calendar events, edits and removals always need your approval."))
        try await restored.setAskModel(.address(url: "http://localhost:\(port)", model: "scripted-calendar"))
        let booking = try await restored.ask("Book the groomer for Friday.", in: nil)
        let proposal = try await answer(booking)
        let event = try XCTUnwrap(proposal.proposals?.first)
        XCTAssertEqual(event.domain, .calendar)
        XCTAssertEqual(event.status, .pending)
        XCTAssertEqual(event.details.map(\.value), ["Friday, 2026-11-27 at 4:00 pm", "Friday, 2026-11-27 at 5:00 pm"])
        let from = try XCTUnwrap(Moment("2026-11-27T00:00:00.000Z"))
        let to = try XCTUnwrap(Moment("2026-11-29T00:00:00.000Z"))
        func checkAppointment(_ starts: [String]) async throws {
            try await deliver(sam, to: jo)
            for device in [sam, jo] {
                let agenda = try await device.agenda(from: from, to: to)
                XCTAssertEqual(agenda.items.filter { $0.title == "Grooming" }.map(\.starts), starts)
            }
        }
        try await checkAppointment([])
        _ = try await restored.askConfirmProposal(chat: booking.chat, message: proposal.id, proposal: event.id, today: today)
        try await checkAppointment(["2026-11-27T16:00"])
        _ = try await restored.askUndoProposal(chat: booking.chat, message: proposal.id, proposal: event.id)
        try await checkAppointment([])
    }

    func testOnlyTheOriginalPersonCanResumeABusyCalendarAfterRecovery() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root)
        let status = try await sam.status()
        let phone = Core(runner: try TempRustRunner(folder: root.appendingPathComponent("New")))
        let invite = try await sam.invite(adult: true)
        _ = try await phone.join(invite: invite, person: status.person, newName: nil, deviceName: "New phone")
        try await sam.setShownAs(key: "old", .busyOnly)
        let event = CalendarReading.Event(sourceId: "visit", title: "Dentist", starts: "2026-11-26T09:00",
                                          ends: "2026-11-26T10:00", startsAt: "2026-11-26T09:00:00.000Z",
                                          endsAt: "2026-11-26T10:00:00.000Z", allDay: false, timeZone: "UTC")
        let reading = CalendarReading(calendar: .init(key: "old", name: "Work", colour: nil, account: "iCloud"),
                                      from: "2026-11-01", to: "2026-12-31", fromAt: "2026-11-01T00:00:00.000Z",
                                      toAt: "2027-01-01T00:00:00.000Z", permission: true, finished: true, events: [event])
        let saved = try await sam.takeCalendarReading(reading)
        let id = try XCTUnwrap(saved.calendar)
        try await deliver(sam, to: jo)
        _ = try await phone.sync()
        let local = [LocalCalendar(key: "new", name: "Work", account: "iCloud")]
        let matches = try await phone.likelyCalendarMatches(local)
        let match = try XCTUnwrap(matches.first)
        XCTAssertEqual(match.calendar, id)
        XCTAssertEqual(match.restoreFrom, status.device)
        let other = try await jo.likelyCalendarMatches(local)
        XCTAssertNil(try XCTUnwrap(other.first).restoreFrom)
        do {
            _ = try await jo.takeOverCalendar(id, key: "new", restoreFrom: status.device)
            XCTFail("Jo cannot automatically resume Sam's calendar")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .recordChanged) }
        _ = try await phone.takeOverCalendar(id, key: match.key, restoreFrom: match.restoreFrom)
        let shown = try await phone.shownAs(key: match.key)
        XCTAssertEqual(shown, .busyOnly)
        try await deliver(phone, to: jo)
        let calendars = try await jo.calendars()
        let updated = try XCTUnwrap(calendars.first { $0.id == id })
        XCTAssertEqual(updated.shownAs, .busyOnly)
        XCTAssertNotEqual(updated.sentBy, status.device)
        let agenda = try await jo.agenda(from: XCTUnwrap(Moment(reading.fromAt)), to: XCTUnwrap(Moment(reading.toAt)))
        XCTAssertTrue(try XCTUnwrap(agenda.items.first).isBusyOnly)
        XCTAssertNil(agenda.items.first?.title)
        try await checkBirthdayCalendar(sam, jo)
    }

    /// The same agenda powers setup, Today, search and the Family Screen.
    /// Keep the original setup scenarios on the real Rust calendar boundary.
    private func checkBirthdayCalendar(_ sam: Core, _ jo: Core) async throws {
        let date = try XCTUnwrap(PartialDate("--12-09"))
        let fields = PersonFields(birthday: .set(date), role: .set("child"), livesHere: .set(true))
        let theo = try await sam.addEntity(NewEntity(name: "Theo", fields: .person(fields)))
        try await deliver(sam, to: jo)
        let from = try XCTUnwrap(Moment("2026-12-08T06:00:00.000Z"))
        let to = try XCTUnwrap(Moment("2026-12-11T06:00:00.000Z"))
        let original = try await sam.agenda(from: from, to: to)
        let ours = try XCTUnwrap(original.items.first { $0.madeBy == "person.birthday_event" })
        XCTAssertEqual(ours.title, "Theo's birthday")
        let after = try XCTUnwrap(Day("2026-12-10"))
        let next = NextBirthday(event: ours.event, day: try XCTUnwrap(Day("2027-12-09")), turns: nil)
        for core in [sam, jo] {
            let page = try await core.entityPage(theo.id, today: after)
            XCTAssertEqual(page.nextBirthday, next)
        }
        for (title, day, keep) in [("Nora's birthday", "09", true), ("Theodore's party", "09", true),
                                  ("Theo’s field trip", "09", true), ("Theo turns 9", "09", false),
                                  ("Theo's birthday", "10", true), ("Birthday - Theo", "09", false),
                                  ("Theo's birthday", "09", false)] {
            let start = "2026-12-" + day
            let end = day == "09" ? "2026-12-10" : "2026-12-11"
            let row = CalendarReading.Event(sourceId: "party", title: title, starts: start, ends: end,
                                            startsAt: start + "T06:00:00.000Z", endsAt: end + "T06:00:00.000Z", allDay: true)
            let reading = CalendarReading(calendar: .init(key: "birthdays", name: "Special days", colour: nil, account: "Local"),
                                          from: "2026-12-08", to: "2026-12-10", fromAt: from.description,
                                          toAt: to.description, permission: true, finished: true, events: [row])
            let saved = try await sam.takeCalendarReading(reading)
            XCTAssertTrue(saved.taken)
            try await deliver(sam, to: jo)
            for device in [sam, jo] {
                let shown = try await device.agenda(from: from, to: to)
                let theirs = try XCTUnwrap(shown.items.first { $0.calendar?.id == saved.calendar })
                XCTAssertEqual(theirs.title, title)
                XCTAssertEqual(theirs.starts, start)
                XCTAssertNotEqual(theirs.event, ours.event)
                XCTAssertEqual(shown.items.contains { $0.event == ours.event }, keep, title)
                XCTAssertEqual(shown.items.count, keep ? 2 : 1)
            }
        }
    }

    func testPrivateTodoUsesOneReviewedEditAndRetainsCreditAcrossSync() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, status) = try await makePair(in: root)
        let day = try XCTUnwrap(Day("2026-12-14"))
        var draft = NewTodo(title: "A surprise", isPrivate: true)
        var delivery = TodoDelivery()
        let made = try await delivery.request(draft).save(sam)
        let replay = try await delivery.request(draft).save(sam)
        XCTAssertEqual(made.entry, replay.entry)
        try await deliver(sam, to: jo)
        let opened = try await sam.todo(made.id, today: day)
        let received = try await jo.todo(made.id, today: day)
        XCTAssertTrue(received.isPrivateTodo)
        XCTAssertEqual(opened.editRevision, received.editRevision)
        _ = try await jo.tick(made.id, on: day)
        try await deliver(jo, to: sam)
        do {
            _ = try await sam.removeTodo(opened)
            XCTFail("A completion changed the reviewed record")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .recordChanged) }
        let completed = try await sam.todo(made.id, today: day)
        draft.title = "Bring dessert"
        draft.timing = .on(due: day.adding(days: 2))
        draft.about = [try XCTUnwrap(status.person)]
        draft.isPrivate = false
        let edit = delivery.request(draft, replacing: completed, keepDone: true)
        let saved = try await edit.save(sam)
        let afterRetry = try await edit.save(sam)
        XCTAssertEqual(saved.entry, afterRetry.entry)
        try await deliver(sam, to: jo)
        let changed = try await jo.todo(made.id, today: day)
        XCTAssertFalse(changed.isPrivateTodo)
        XCTAssertEqual(changed.ticks.count, 1)
        XCTAssertEqual(changed.ticks.first?.on, day)
        XCTAssertEqual(changed.ticks.first?.by, status.person)
        XCTAssertEqual(changed.due?.done, true)
        XCTAssertEqual(changed.about, draft.about)
        try await sam.undo(XCTUnwrap(saved.entry))
        try await deliver(sam, to: jo)
        let restored = try await jo.todo(made.id, today: day)
        XCTAssertEqual(restored, completed)
        try await checkReviewedCompletion(sam, jo, restored, day: day, who: XCTUnwrap(status.person))
        try await checkReviewedAppointment(sam, jo, day: day, assigned: XCTUnwrap(status.person))
        try await checkReviewedReminder(sam, jo, day: day)
    }

    private func checkReviewedReminder(_ sam: Core, _ jo: Core, day: Day) async throws {
        let timing = Timing.repeats(every: try XCTUnwrap(Length("P2W")), firstDue: day)
        let task = try await sam.addTodo(NewTodo(title: "Clean the fish tank", timing: timing))
        try await deliver(sam, to: jo)
        let wall = try XCTUnwrap(WallTime(day: day, hour: 7, minute: 30))
        let plan = try await sam.notificationPlan(now: wall, hour: 8, minute: 0)
        let alert = try XCTUnwrap(plan.schedule.first { $0.todo == task.id && $0.why == "due" })
        XCTAssertTrue(alert.repeats)
        XCTAssertEqual(alert.due, day)
        let target = try XCTUnwrap(ReminderReview(fields: alert.review.fields))
        XCTAssertEqual(target, alert.review)
        var old = alert.review.fields
        old.removeValue(forKey: "revision")
        XCTAssertNil(ReminderReview(fields: old))
        old["revision"] = alert.revision
        old["due"] = "2026-02-30"
        XCTAssertNil(ReminderReview(fields: old))
        let later = try await sam.notificationPlan(now: wall, hour: 10, minute: 0)
        XCTAssertEqual(plan.schedule.map(\.id), later.schedule.map(\.id))
        XCTAssertNotEqual(plan.version, later.version)
        do {
            try await sam.notificationsScheduled(plan)
            XCTFail("The earlier alert confirmed the later time")
        } catch let error as CoreRefusal { XCTAssertEqual(error.code, .planChanged) }
        try await sam.notificationsScheduled(later)
        let seen = try await sam.todo(task.id, today: day, reminder: target)
        XCTAssertEqual(seen.editRevision, target.revision)
        let command = CoreRequest<Done>.skip(todo: task.id, on: day, reminder: target)
        let saved = try await sam.perform(command)
        let again = try await sam.perform(command)
        XCTAssertEqual(saved.entry, again.entry)
        try await deliver(sam, to: jo)
        do {
            _ = try await jo.todo(task.id, today: day, reminder: target)
            XCTFail("An older alert still opens a completed round")
        } catch let error as CoreRefusal { XCTAssertEqual(error.code, .recordChanged) }
        do {
            _ = try await jo.tick(task.id, on: day.adding(days: 1), reminder: target)
            XCTFail("An older alert completed the following round")
        } catch let error as CoreRefusal { XCTAssertEqual(error.code, .recordChanged) }
        try await sam.undo(XCTUnwrap(saved.entry))
        try await deliver(sam, to: jo)
        let restored = try await jo.todo(task.id, today: day, reminder: target)
        XCTAssertEqual(restored, seen)
    }

    private func checkReviewedCompletion(_ sam: Core, _ jo: Core, _ first: TodoSheet, day: Day, who: RowID) async throws {
        _ = try await sam.tick(first.id, on: day.adding(days: 1))
        do {
            _ = try await sam.perform(first.correctCompletion(to: nil))
            XCTFail("An older sheet took back a newer tick")
        } catch let error as CoreRefusal { XCTAssertEqual(error.code, .recordChanged) }
        try await deliver(sam, to: jo)
        let both = try await sam.todo(first.id, today: day)
        XCTAssertEqual(both.ticks.count, 2)
        for person in [who, nil] {
            let request = both.correctCompletion(to: person)
            let saved = try await sam.perform(request)
            let replay = try await sam.perform(request)
            XCTAssertEqual(saved.entry, replay.entry)
            try await deliver(sam, to: jo)
            let after = try await jo.todo(first.id, today: day)
            XCTAssertEqual(after.ticks.count, person == nil ? 0 : 1)
            XCTAssertEqual(after.due?.done, person != nil)
            XCTAssertEqual(after.ticks.first?.by, person)
            if person != nil { XCTAssertEqual(after.ticks.first?.on, day.adding(days: 1)) }
            try await sam.undo(XCTUnwrap(saved.entry))
            try await deliver(sam, to: jo)
            let original = try await jo.todo(first.id, today: day)
            XCTAssertEqual(original, both)
        }
    }

    func testJoCanRelinkTheMovedAppointmentAfterCorrectingACompletion() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root, setupMailbox: true)
        let prior = try XCTUnwrap(Day("2026-12-15"))
        let today = prior.adding(days: 7)
        let due = prior.adding(days: 14)
        let first = due.adding(days: 1)
        let moved = first.adding(days: 7)
        let timing = Timing.repeats(every: try XCTUnwrap(Length("P2W")), firstDue: nil)
        let task = try await sam.addTodo(NewTodo(title: "Water the roses", timing: timing, lastDone: prior))
        let initial = try await sam.todo(task.id, today: today)
        let round = try XCTUnwrap(AppointmentDraft(initial))
        var visit = NewEvent(title: "Rose appointment", starts: .day(first), ends: .day(first.adding(days: 1)),
                             allDay: true, timeZone: nil, repeats: nil, place: nil)
        let event = try await sam.addEvent(visit, booking: round.booking)
        _ = try await sam.addEvent(visit)
        let opening = try await sam.event(event.event)
        visit.starts = .day(moved)
        visit.ends = .day(moved.adding(days: 1))
        _ = try await EventClock.update(opening, visit, repeats: .never, whom: []).save(sam)
        _ = try await sam.tick(task.id, on: today)
        let ticked = try await sam.todo(task.id, today: today)
        _ = try await sam.changeTodo(task.id, TodoChange(note: .set("Leave the gate closed"), revision: ticked.editRevision))
        try await deliver(sam, to: jo)
        let completed = try await jo.todo(task.id, today: today)
        XCTAssertNil(completed.appointment)
        XCTAssertEqual(completed.ticks.count, 2)
        let correction = try await jo.perform(completed.correctCompletion(to: nil))
        let restored = try await jo.todo(task.id, today: today)
        XCTAssertEqual(restored.due?.due, due)
        let review = try XCTUnwrap(AppointmentDraft(restored))
        do {
            _ = try await jo.tieAppointment(review.booking, event: opening.item)
            XCTFail("A second move must require review")
        } catch let error as CoreRefusal { XCTAssertEqual(error.code, .recordChanged) }
        let from = Moment(today.start(in: .gmt)), to = Moment(moved.adding(days: 3).start(in: .gmt))
        let agenda = try await jo.agenda(from: from, to: to)
        let week = Booking.week(review.due, today: today, weekStarts: agenda.weekStarts)
        XCTAssertFalse(Booking.events(agenda.items, week: week, today: today).contains { $0.event == event.event })
        let later = Booking.events(agenda.items, week: week.adding(days: 7), today: today)
        let selected = try XCTUnwrap(later.first { $0.event == event.event })
        let saved = try await jo.tieAppointment(review.booking, event: selected)
        XCTAssertNotEqual(saved.entry, correction.entry)
        try await deliver(jo, to: sam)
        for copy in [sam, jo] {
            let linked = try await copy.todo(task.id, today: today)
            XCTAssertEqual(linked.appointment, event.event)
            XCTAssertEqual(linked.due?.due, moved)
            XCTAssertEqual(linked.note, "Leave the gate closed")
            let direct = try await copy.event(event.event).item
            XCTAssertEqual(Booking.summary(direct, due: linked.due?.due), TodayWords.booked(selected))
            XCTAssertNil(Booking.summary(direct, due: first))
            XCTAssertNil(Booking.summary(nil, due: moved))
            XCTAssertEqual(linked.ticks.map(\.on), [prior])
            let current = try await copy.agenda(from: from, to: to)
            XCTAssertEqual(current.items.filter { $0.title == visit.title }.count, 2)
        }
    }

    private func checkReviewedAppointment(_ sam: Core, _ jo: Core, day: Day, assigned: RowID) async throws {
        let timing = Timing.repeats(every: try XCTUnwrap(Length("P8W")), firstDue: day)
        let task = try await sam.addTodo(NewTodo(title: "Biscuit grooming", timing: timing))
        let tomorrow = day.adding(days: 1)
        let event = NewEvent(title: "Grooming", starts: .day(tomorrow), ends: .day(tomorrow.adding(days: 1)),
                             allDay: true, timeZone: nil, repeats: nil, place: nil)
        var delivery = EventDelivery()
        let initial = try await sam.todo(task.id, today: day)
        let old = try XCTUnwrap(AppointmentDraft(initial))
        let stale = delivery.request(EventCreation(new: event, booking: old.booking))
        try await deliver(sam, to: jo)
        _ = try await jo.tick(task.id, on: day)
        try await deliver(jo, to: sam)
        do {
            _ = try await sam.perform(stale)
            XCTFail("A stale round must not create an event")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .recordChanged) }
        let before = try await sam.todo(task.id, today: day)
        let round = try XCTUnwrap(AppointmentDraft(before))
        var sameDay = event
        sameDay.starts = .day(day)
        sameDay.ends = .day(tomorrow)
        do {
            _ = try await sam.perform(delivery.request(EventCreation(new: sameDay, booking: round.booking)))
            XCTFail("The completion already covers this day")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .recordChanged) }
        let unchanged = try await sam.todo(task.id, today: day)
        XCTAssertEqual(unchanged, before)
        let request = delivery.request(EventCreation(new: event, note: "Bring the leash", booking: round.booking))
        let added = try await sam.perform(request)
        let retried = try await sam.perform(request)
        XCTAssertEqual(retried.entry, added.entry)
        try await deliver(sam, to: jo)
        let received = try await jo.todo(task.id, today: day)
        XCTAssertEqual(received.appointment, added.event)
        XCTAssertEqual(received.due?.due, tomorrow)
        let original = try await sam.event(added.event)
        let seen = try await jo.event(added.event)
        _ = try await jo.setEventFor(seen, whom: [assigned])
        try await deliver(jo, to: sam)
        do {
            _ = try await sam.removeOwnEvent(added.event, revision: original.editRevision)
            XCTFail("An assignment changed while the editor was open")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .recordChanged) }
        let reviewed = try await sam.event(added.event)
        var rename = event
        rename.title = "Grooming and trim"
        let edit = EventClock.update(reviewed, rename, repeats: .never, whom: [])
        XCTAssertNil(edit.change.time)
        let saved = try await edit.save(sam)
        try await deliver(sam, to: jo)
        let changed = try await jo.event(added.event)
        XCTAssertEqual(changed.item.title, rename.title)
        XCTAssertTrue(changed.item.forWhom.isEmpty)
        XCTAssertEqual(changed.item.note, "Bring the leash")
        try await sam.undo(XCTUnwrap(saved.entry))
        try await deliver(sam, to: jo)
        let restored = try await jo.event(added.event)
        XCTAssertEqual(restored, reviewed)
        try await sam.undo(added.entry)
        try await deliver(sam, to: jo)
        let unbooked = try await jo.todo(task.id, today: day)
        XCTAssertNil(unbooked.appointment)
        do {
            _ = try await jo.event(added.event)
            XCTFail("Undo left the added event behind")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .notThere) }
    }

    func testPreviewAppointmentAndFamilyNoteEachHaveOneUndo() async throws {
        let preview = Core(runner: PreviewRunner())
        let day = Day.today(in: .current)
        let todos = try await preview.due(today: day)
        let task = try XCTUnwrap(todos.first { $0.repeats })
        let before = try await preview.todo(task.id, today: day)
        let round = try XCTUnwrap(AppointmentDraft(before))
        let new = NewEvent(title: "At the groomer", starts: .day(day), ends: .day(day.adding(days: 1)),
                           allDay: true, timeZone: nil, repeats: nil, place: nil)
        let made = try await preview.addEvent(new, forWhom: round.whom, booking: round.booking)
        XCTAssertNil(made.write)
        let booked = try await preview.todo(task.id, today: day)
        XCTAssertEqual(booked.appointment, made.event)
        let opened = try await preview.event(made.event)
        XCTAssertEqual(opened.item.forWhom.map(\.entity), round.whom)
        let edit = try await preview.setEventNote(opened, "Bring the leash")
        let changed = try await preview.event(made.event)
        XCTAssertEqual(changed.item.note, "Bring the leash")
        do {
            _ = try await preview.removeOwnEvent(made.event, revision: opened.editRevision)
            XCTFail("An earlier preview draft removed a later edit")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .recordChanged) }
        try await preview.undo(XCTUnwrap(edit.entry))
        let restored = try await preview.event(made.event)
        XCTAssertEqual(restored, opened)
        try await preview.undo(made.entry)
        let unbooked = try await preview.todo(task.id, today: day)
        XCTAssertEqual(unbooked, before)
        do {
            _ = try await preview.event(made.event)
            XCTFail("Undo left the preview event behind")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .notThere) }
    }

    func testListPreviewUsesTheSamePersonalForm() async throws {
        let core = Core(runner: PreviewRunner())
        let id = try await core.addList(name: "Birthday gifts", icon: "gift", isPrivate: true).id
        let summary = try await core.familyLists().first { $0.id == id }
        XCTAssertEqual(summary?.isPrivateList, true)
        let list = try await core.familyList(id)
        XCTAssertEqual(list.name, "Birthday gifts")
        XCTAssertTrue(list.isPrivateList)
    }

    func testPrivacyAndNameTravelTogetherAndUndoTogether() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root)
        var delivery = ListDelivery()
        let create = FamilyListForm.create(name: "Birthday gifts", icon: "gift", isPrivate: true)
        let made = try await sam.perform(delivery.request(create))
        try await deliver(sam, to: jo)
        let received = try await jo.familyList(made.id)
        XCTAssertTrue(received.isPrivateList)
        let replay = try await sam.perform(delivery.request(create))
        XCTAssertEqual(made.entry, replay.entry)
        let edit = ListsRules.ListEdit(name: "Packing", icon: "bag", isPrivate: false, from: received)
        let form = try XCTUnwrap(edit.form(for: made.id))
        let saved = try await jo.perform(.saveList(form: form))
        try await deliver(jo, to: sam)
        let changed = try await sam.familyList(made.id)
        XCTAssertEqual(changed.name, "Packing")
        XCTAssertFalse(changed.isPrivateList)
        try await jo.undo(XCTUnwrap(saved.entry))
        try await deliver(jo, to: sam)
        let restored = try await sam.familyList(made.id)
        XCTAssertEqual(restored.name, "Birthday gifts")
        XCTAssertTrue(restored.isPrivateList)
        try await checkReviewedContact(sam, jo)
        try await checkPhotoDestination(sam, jo)
    }

    private func checkPhotoDestination(_ sam: Core, _ jo: Core) async throws {
        _ = try await sam.setHouseholdApp(.photos, enabled: true)
        var make = PhotoDelivery(nil, access: 1)
        var draft = PhotoCollectionDraft()
        draft.title = "Lake trip"
        let made = try await make.request(draft, access: 1).send(sam)
        let retry = try await make.request(draft, access: 1).send(sam)
        XCTAssertEqual(retry.entry, made.entry)
        XCTAssertEqual(retry.repeated, true)
        XCTAssertThrowsError(try make.request(draft, access: 2))
        try await deliver(sam, to: jo)
        let album = try await sam.photoCollection(made.id).collection
        let destination = try XCTUnwrap(album.destination)
        let first = NewPhotoPick(destination: destination, refKey: "immich:lake")
        let chosen = try await jo.addPhotoPick(made.id, first)
        try await deliver(jo, to: sam)
        var editing = PhotoDelivery(album, access: 1)
        draft.kind = .frame
        do {
            _ = try await editing.request(draft, access: 1).send(sam)
            XCTFail("A new photo appeared on a frame without review")
        } catch let e as CoreRefusal { XCTAssertEqual(e.code, .recordChanged) }
        do {
            _ = try await sam.removePhotoCollection(album)
            XCTFail("Removed a collection with a new photo")
        } catch let e as CoreRefusal { XCTAssertEqual(e.code, .recordChanged) }
        let reviewed = try await sam.photoCollection(made.id)
        XCTAssertEqual(reviewed.picks.map(\.id), [chosen.id])
        XCTAssertEqual(reviewed.collection.destination, destination)
        XCTAssertNotEqual(reviewed.collection.revision, album.revision)
        var latest = PhotoDelivery(reviewed.collection, access: 1)
        _ = try await latest.request(draft, access: 1).send(sam)
        try await deliver(sam, to: jo)
        let next = NewPhotoPick(destination: destination, refKey: "immich:boat")
        do {
            _ = try await jo.addPhotoPick(made.id, next)
            XCTFail("Added a private selection to a frame")
        } catch let e as CoreRefusal { XCTAssertEqual(e.code, .recordChanged) }
        let frame = try await jo.photoCollection(made.id)
        XCTAssertTrue(frame.collection.isFrame)
        XCTAssertEqual(frame.picks.map(\.id), [chosen.id])
        let liked = try await jo.togglePhotoVote(chosen.id, on: true)
        XCTAssertTrue(liked.voted)
        try await deliver(jo, to: sam)
        let removed = try await sam.removePhotoCollection(frame.collection)
        try await sam.undo(XCTUnwrap(removed.entry))
        try await deliver(sam, to: jo)
        let back = try await jo.photoCollection(made.id)
        XCTAssertEqual(back.collection.voteCount, 1)
        XCTAssertEqual(back.picks.map(\.id), [chosen.id])
    }

    @MainActor
    func testPhotoPickerRetainsTheAlbumAndAccessThatOpenedIt() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let albums = try await store.read { try await $0.photoCollections() }
        let original = try XCTUnwrap(albums.first(where: { !$0.isFull && !$0.isFrame }))
        let target = store.photoDestination(original)
        let pick = NewPhotoPick(refKey: "immich:porch")
        let wrong = PhotoDestination(id: target.id, destination: target.destination, access: target.access + 1)
        let refused = await store.deliverPhotos([pick], to: wrong, starting: PhotoPicksAdded())
        XCTAssertEqual(refused.refusal?.code, .recordChanged)
        var editor = PhotoDelivery(original, access: store.accessGeneration)
        var draft = PhotoCollectionDraft(original)
        draft.kind = .frame
        _ = try await editor.request(draft, access: store.accessGeneration).save(in: store)
        let stale = await store.deliverPhotos([pick], to: target, starting: PhotoPicksAdded())
        XCTAssertEqual(stale.refusal?.code, .recordChanged)
        let current = try await store.newPhotoDestination(original.id)
        let delivered = await store.deliverPhotos([pick], to: current, starting: PhotoPicksAdded())
        XCTAssertEqual(delivered.added, 1)
        let after = try await store.read { try await $0.photoCollection(original.id) }
        XCTAssertEqual(after.collection.pickCount, original.pickCount + 1)
    }

    private func checkReviewedContact(_ sam: Core, _ jo: Core) async throws {
        _ = try await sam.setHouseholdApp(.contacts, enabled: true)
        var adding = ContactDelivery(nil)
        var household = ContactDraft()
        household.label = "The Okafors"
        household.tags = ["family", "neighbors"]
        let made = try await adding.request(household).send(sam)
        let recovered = try await adding.request(household).send(sam)
        XCTAssertEqual(recovered.id, made.id)
        XCTAssertEqual(recovered.repeated, true)
        try await deliver(sam, to: jo)
        let original = try await sam.contact(made.id)
        var sheet = ContactDelivery(original)
        var draft = ContactDraft(original)
        draft.greeting = "Chidi and Ada"
        draft.tags.append("book_club")
        var other = ContactDelivery(try await jo.contact(made.id))
        var move = ContactDraft(original)
        move.street1 = "77 Elm Ave"
        move.tags = ["pool", "neighbors"]
        _ = try await other.request(move).send(jo)
        try await deliver(jo, to: sam)
        let latest = try await sam.contact(made.id)
        var stale = draft
        stale.street1 = "12 Oak St"
        do {
            _ = try await sheet.request(stale).send(sam)
            XCTFail("A stale address changed the household")
        } catch let e as CoreRefusal { XCTAssertEqual(e.code, .recordChanged) }
        let afterFailure = try await sam.contact(made.id)
        XCTAssertEqual(afterFailure, latest)
        let saved = try await sheet.request(draft).send(sam)
        try await deliver(sam, to: jo)
        let edited = try await jo.contact(made.id)
        XCTAssertEqual(edited.street1, "77 Elm Ave")
        XCTAssertEqual(edited.greeting, "Chidi and Ada")
        XCTAssertEqual(edited.tags, ["book_club", "neighbors", "pool"])
        try await sam.undo(XCTUnwrap(saved.entry))
        let repeated = try await sheet.request(draft).send(sam)
        XCTAssertEqual(repeated.repeated, true)
        XCTAssertEqual(repeated.entry, saved.entry)
        try await deliver(sam, to: jo)
        let restored = try await jo.contact(made.id)
        XCTAssertEqual(restored, latest)
        try await checkContactFile(sam, jo, restored)
    }

    private func checkContactFile(_ sam: Core, _ jo: Core, _ contact: Contact) async throws {
        var file = CsvImport(csv: "Name,Street,Tags\nThe Okafors,5 Oak St,school\n", year: "2026")
        let first = try await sam.previewContactsCSV(file)
        XCTAssertEqual(first.rows.first?.household, contact.id)
        file.revision = try XCTUnwrap(first.revision)
        var editor = ContactDelivery(contact)
        var draft = ContactDraft(contact)
        draft.street1 = "6 Oak St"
        _ = try await editor.request(draft).send(jo)
        try await deliver(jo, to: sam)
        do {
            _ = try await sam.perform(.contactsImportCsv(file: file))
            XCTFail("Imported over the other address")
        } catch let e as CoreRefusal { XCTAssertEqual(e.code, .recordChanged) }
        let latest = try await sam.contact(contact.id)
        XCTAssertEqual(latest.street1, "6 Oak St")
        XCTAssertEqual(latest.tags, contact.tags)
        XCTAssertTrue(latest.cardYears.isEmpty)
        file.revision = nil
        let preview = try await sam.previewContactsCSV(file)
        XCTAssertEqual(first.rows, preview.rows)
        XCTAssertNotEqual(first.revision, preview.revision)
        file.revision = try XCTUnwrap(preview.revision)
        let approved = CoreRequest<CsvImported>.contactsImportCsv(file: file)
        let result = try await sam.perform(approved)
        XCTAssertEqual(result.updated, 1)
        let retry = try await sam.perform(approved)
        XCTAssertTrue(retry.repeated)
        XCTAssertEqual(retry.entries, result.entries)
        try await deliver(sam, to: jo)
        let received = try await jo.contact(contact.id)
        XCTAssertEqual(received.street1, "5 Oak St")
        XCTAssertTrue(received.tags.contains("school"))
        XCTAssertEqual(received.cardYears.first?.year, "2026")
        let export = try await jo.exportContactsCSV(CsvExport(tag: "school", year: "2026"))
        XCTAssertEqual(export.rows, 1)
        XCTAssertTrue(export.csv.contains("5 Oak St"))
    }

    @MainActor
    func testImportWaitsForTheDisplayedOptionsAndRefreshesAStalePreview() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let sheet = ContactsImporting(csv: "Name,Street\nThe Okafors,12 Oak Ave\n", fileName: "Family.csv", year: "2026")
        await sheet.refresh(store)
        XCTAssertTrue(sheet.canImport)
        sheet.defaultTag = "school"
        XCTAssertFalse(sheet.canImport)
        let early = await sheet.run(store)
        XCTAssertNil(early)
        await sheet.refresh(store)
        XCTAssertTrue(sheet.canImport)
        _ = try await store.change { try await $0.addContact(NewContact(label: "Neighbors")) }
        let stale = await sheet.run(store)
        XCTAssertNil(stale)
        XCTAssertNotNil(sheet.failure)
        XCTAssertTrue(sheet.canImport)
        let fresh = await sheet.run(store)
        XCTAssertEqual(fresh?.added, 1)
        XCTAssertFalse(sheet.canImport)
        let check = try await store.read { try await $0.contacts(ContactsFilter(tag: "school")) }
        XCTAssertEqual(check.filter { $0.label == "The Okafors" }.count, 1)
    }

    func testPreviewContactFormDeliversTagsAndFieldsTogether() async throws {
        let core = Core(runner: PreviewRunner())
        let made = try await core.addContact(NewContact(label: "The Okafors"))
        let contact = try await core.contact(made.id)
        var sheet = ContactDelivery(contact)
        var draft = ContactDraft(contact)
        let empty = try await sheet.request(draft).send(core)
        XCTAssertNil(empty.entry)
        draft.greeting = "Ada"
        draft.tags.append("neighbors")
        _ = try await sheet.request(draft).send(core)
        let saved = try await core.contact(made.id)
        XCTAssertEqual(saved.greeting, "Ada")
        XCTAssertEqual(saved.tags, ["neighbors"])
    }

    func testOneBookmarkFollowsACustomApplianceWhenJoMovesIt() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root)
        let fields = ApplianceFields(kind: .set("other"), location: .set("Kitchen"))
        let maker = try await sam.addEntity(NewEntity(name: "Coffee maker", fields: .appliance(fields))).id
        var marked = HouseholdProgress()
        marked.toggle(maker)
        func check(_ lists: HomeLists, kitchen: Bool) {
            let systems = HouseholdAreaContent(.systems, lists: lists, progress: marked)
            let other = HouseholdAreaContent(.kitchen, lists: lists, progress: HouseholdProgress(),
                                             systemBookmarks: marked.revisit)
            XCTAssertEqual(systems.saved.map(\.id), [maker])
            XCTAssertNil(systems.saved.first?.model)
            XCTAssertEqual(other.saved.map(\.id), kitchen ? [maker] : [])
            XCTAssertEqual(lists.guide?.bookmarkAreas[maker], "systems")
            XCTAssertEqual(HouseholdLater.groups([systems, other]).flatMap(\.saved).map(\.id), [maker])
            XCTAssertTrue(HouseholdAreaContent(.systems, lists: lists, progress: HouseholdProgress()).later.saved.isEmpty)
        }
        let first = try await sam.homeLists()
        check(first, kitchen: true)
        try await deliver(sam, to: jo)
        let received = try await jo.homeLists()
        XCTAssertEqual(received.guide, first.guide)
        let change = EntityChange(fields: .appliance(ApplianceFields(location: .set("Garage"))))
        _ = try await jo.changeEntity(maker, change)
        try await deliver(jo, to: sam)
        let moved = try await sam.homeLists()
        check(moved, kitchen: false)
        XCTAssertEqual(moved.appliances.first?.location, "Garage")
    }

    #if os(iOS)
    @MainActor
    private func checkFamilyScreenEvent(_ tablet: Core, _ jo: Core) async throws {
        let rule = "FREQ=WEEKLY;BYDAY=WE,FR;COUNT=8"
        let trip = NewEvent(title: "Camp", starts: EventStart("2026-12-02T23:51")!, ends: EventStart("2026-12-04T09:07")!,
                            allDay: false, timeZone: "America/Chicago", repeats: rule, place: "East station")
        let id = try await jo.addEvent(trip).event
        try await deliver(jo, to: tablet)
        let view = try await tablet.event(id)
        let review = try XCTUnwrap(ScreenEventReview(view))
        var draft = review.original
        XCTAssertEqual(draft.end, DayMinute(9, 7))
        XCTAssertEqual(draft.lastDay(keeping: review), Day("2026-12-04"))
        draft.title = "Family camp"
        let rename = try review.edit(draft, zone: .gmt)
        XCTAssertNil(rename.change.time)
        XCTAssertNil(rename.whom)
        XCTAssertEqual(rename.change.repeats, .keep)
        draft.start = DayMinute(23, 21)
        let move = try review.edit(draft, zone: .gmt)
        XCTAssertEqual(move.change.time?.repeats, rule)
        XCTAssertEqual(move.change.time?.ends.description, "2026-12-04T09:07")
        let model = ScreenModel()
        var snapshot = ScreenModelTests.snapshot()
        snapshot.isSharedDevice = true
        snapshot.eventsEdit = "anyone"
        model.use(snapshot)
        model.saveEditedEvent(review, draft)
        XCTAssertEqual(model.sheet, .code(.changeEvent(review, draft)))
        model.requestRemoveEvent(review)
        XCTAssertEqual(model.sheet, .code(.removeEvent(review)))
        model.stop()
        XCTAssertNil(model.sheet)
        _ = try await jo.setEventNote(view, "Pack for the rain")
        try await deliver(jo, to: tablet)
        do {
            _ = try await rename.save(tablet)
            XCTFail("Saved a stale screen review")
        } catch let error as CoreRefusal { XCTAssertEqual(error.code, .recordChanged) }
    }
    #endif

    func testFamilyScreenRevalidatesPersonalActionsAndOffersOnlyCurrentUndo() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (tablet, jo, _) = try await makePair(in: root)
        _ = try await tablet.setDeviceType("tablet")
        let id = try await tablet.status().device
        let gifts = try await tablet.addList(name: "Surprises", icon: "gift").id
        _ = try await tablet.setPrivate(table: "list", gifts, true)
        let old = try await tablet.addListItems(["Gift wrap"], to: gifts)
        let apples = try await tablet.addListItems(["Apples"], to: nil)
        let read = Command(.list, saves: true, ["list": gifts])
        let before: FamilyList = try await tablet.call(read, member: "list")
        XCTAssertEqual(before.toGet.map(\.id), [old.id])
        try await deliver(tablet, to: jo)
        _ = try await jo.setDeviceSettings(id, DeviceSettingsChange(familyScreen: true))
        try await deliver(jo, to: tablet)
        let settings = try await tablet.deviceSettings()
        XCTAssertTrue(settings.familyScreen)
        XCTAssertEqual(settings.deviceType, "tablet")
        let household = try await tablet.household()
        XCTAssertTrue(household.listsEnabled)
        XCTAssertEqual(household.canManageApps, false)
        XCTAssertEqual(household.surface(.lists), .board)
        XCTAssertEqual(household.surface(.contacts), .hidden)
        XCTAssertEqual(household.surface(.photos), .frame)
        let people = try await tablet.homeLists()
        XCTAssertEqual(Set(people.people.map(\.name)), ["Sam", "Jo"])
        let lists = try await tablet.familyLists()
        XCTAssertFalse(lists.contains { $0.id == gifts })
        do {
            let _: FamilyList = try await tablet.call(read, member: "list")
            XCTFail("A reply from the personal layout was replayed")
        } catch let error as CoreRefusal { XCTAssertEqual(error.code, .notThere) }
        do {
            _ = try await tablet.tickListItem(old.id, ticked: true)
            XCTFail("A hidden item was ticked")
        } catch let error as CoreRefusal { XCTAssertEqual(error.code, .notOnAScreen) }
        do {
            try await tablet.undo(XCTUnwrap(old.entry))
            XCTFail("A personal Undo was used on a Family Screen")
        } catch let error as CoreRefusal { XCTAssertEqual(error.code, .tooLateToUndo) }
        #if os(iOS)
        try await checkFamilyScreenEvent(tablet, jo)
        #endif
        let selector = try await tablet.homeLists()
        XCTAssertEqual(selector.guide, .empty)
        XCTAssertTrue(HouseholdArea.allCases.allSatisfy { $0.suggestions(in: selector).isEmpty })
        let tick = try await tablet.tickListItem(apples.id, ticked: true)
        let checked = try await tablet.familyList()
        XCTAssertEqual(checked.chips, ["Apples"])
        XCTAssertTrue(checked.suggestions.isEmpty)
        try await tablet.undo(XCTUnwrap(tick.entry))
        _ = try await tablet.setDeviceSettings(id, DeviceSettingsChange(familyScreen: false))
        let personal = try await tablet.familyList(gifts)
        XCTAssertEqual(personal.toGet.map(\.id), [old.id])
        try await deliver(tablet, to: jo)
        let remote = try await jo.familyList()
        XCTAssertEqual(remote.toGet.map(\.id), [apples.id])
        _ = try await jo.tickListItem(apples.id, ticked: true)
        _ = try await jo.clearTicked(remote.id)
        try await deliver(jo, to: tablet)
        let cleared = try await tablet.familyList()
        XCTAssertEqual(cleared.suggestions, ["Apples"])
        try await checkKitchenTickAndReward(tablet, in: root)
    }

    private final class LostVisitReply: CoreRunner {
        let underlying: CoreRunner
        var folder: URL? { underlying.folder }
        init(_ runner: CoreRunner) { underlying = runner }

        func run(_ json: Data) async -> Data {
            let reply = await underlying.run(json)
            guard let request = try? JSONSerialization.jsonObject(with: json) as? [String: Any],
                  request["do"] as? String == "save_service",
                  let saved = try? JSONSerialization.jsonObject(with: reply) as? [String: Any],
                  saved["entry"] is String else { return reply }
            return Data(#"{"ok":true}"#.utf8)
        }
    }

    @MainActor
    func testVisitEditorLosesItsReceiptAndReopensOnTheSameCopy() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, joStatus) = try await makePair(in: root, setupMailbox: true)
        let day = try XCTUnwrap(Day("2024-08-30"))
        let due = try XCTUnwrap(Day("2024-09-01"))
        let entity = try await sam.addEntity(NewEntity(name: "The Honda", fields: .vehicle(VehicleFields(kind: .set("car"))))).id
        let every = try XCTUnwrap(Length("P6M"))
        _ = try await sam.addTodo(NewTodo(title: "Oil change", about: [entity], timing: .repeats(every: every, firstDue: due)))
        func history(_ device: Core) async throws -> ServiceHistory {
            let page = try await device.entityPage(entity, today: day)
            return try XCTUnwrap(page.service)
        }
        let before = try await history(sam)
        let choice = try XCTUnwrap(before.reminders?.first)
        var form = ServiceForm()
        form.work = ["oil_change"]
        form.date = DateDraft(PartialDate(day.description))
        form.selected = [choice]
        form.reading = "0"
        let draft = try XCTUnwrap(form.draft(correcting: false, today: day))
        do {
            let store = HomeStore(runner: LostVisitReply(sam.runner), preview: true)
            await store.refresh()
            let interrupted = VisitEditor()
            await interrupted.open(entity, store: store)
            do {
                _ = try await interrupted.submit(draft, store: store)
                XCTFail("Accepted a missing receipt")
            } catch {
                XCTAssertEqual(interrupted.title, "Finish")
                XCTAssertEqual(interrupted.pending?.service, draft)
            }
        }
        let store = HomeStore(runner: sam.runner, preview: true)
        await store.refresh()
        let opened = VisitEditor()
        let second = VisitEditor()
        await opened.open(entity, store: store)
        await second.open(entity, store: store)
        XCTAssertEqual(opened.title, "Finish")
        let result = try await opened.submit(nil, store: store)
        guard case .saved(let receipt, true) = result else { return XCTFail("Lost the original Undo") }
        do {
            _ = try await second.submit(nil, store: store)
            XCTFail("Another window already finished this visit")
        } catch let error as CoreRefusal {
            XCTAssertEqual(error.code, .recordChanged)
            XCTAssertNil(second.pending)
        }
        try await deliver(sam, to: jo)
        let after = try await history(jo)
        XCTAssertEqual(after.records.map(\.id), [receipt.id])
        XCTAssertEqual(after.reminders?.first?.due, Day("2025-02-28"))
        try await sam.undo(XCTUnwrap(receipt.entry))
        try await deliver(sam, to: jo)
        let undone = try await history(jo)
        XCTAssertTrue(undone.records.isEmpty)
        XCTAssertEqual(undone.reminders, before.reminders)
        guard case .saved(let later, false) = try await second.submit(draft, store: store) else {
            return XCTFail("An intentional new visit was blocked")
        }
        XCTAssertNotEqual(later.entry, receipt.entry)
        let cancelled = VisitEditor()
        await cancelled.open(entity, store: store)
        cancelled.form = form
        cancelled.form.note = "Sam’s note"
        _ = try await sam.setDevicePerson(try XCTUnwrap(joStatus.person), newName: nil, change: true)
        await store.refresh()
        do {
            _ = try await cancelled.submit(draft, store: store)
            XCTFail("An old editor should close when the person changes")
        } catch is CancellationError {}
        let stale = await cancelled.save(removing: false, pet: false, store: store, describe: { _ in nil })
        XCTAssertNil(stale)
        XCTAssertTrue(cancelled.form.note.isEmpty)
        XCTAssertFalse(cancelled.loaded)
        let final = try await history(sam)
        XCTAssertEqual(final.records.map(\.id), [later.id])
    }

    @MainActor
    func testPortraitKeepsTheReviewedPageOwnerAndExplicitColour() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root, setupMailbox: true)
        let pet = NewEntity(name: "Biscuit", picture: "animal-01", fields: .animal(AnimalFields(kind: .set("dog"))))
        let id = try await sam.addEntity(pet).id
        try await deliver(sam, to: jo)
        let today = try XCTUnwrap(Day("2026-12-14"))
        let store = HomeStore(runner: sam.runner, preview: true)
        await store.refresh()
        let page = try await sam.entityPage(id, today: today)
        var pending = PortraitDraft(page, access: store.accessGeneration, kind: "dog")
        pending.choice = .face("animal-01")
        XCTAssertFalse(pending.changed)
        pending.choice = .letter
        XCTAssertTrue(pending.changed)
        XCTAssertNil(pending.shown)
        var retired = PortraitDraft(page, access: store.accessGeneration + 1, kind: "dog")
        retired.choice = .letter
        do {
            _ = try await store.savePortrait(retired)
            XCTFail("Saved with another person's draft")
        } catch let e as CoreRefusal { XCTAssertEqual(e.code, .recordChanged) }

        let before = try await jo.colours()
        let automatic = try XCTUnwrap(before.colours[id])
        XCTAssertFalse(automatic.picked)
        let edit = EntityPageEdit(revision: try XCTUnwrap(page.editRevision), colour: .set(automatic.colour))
        let picked = try await jo.editEntity(id, edit)
        try await deliver(jo, to: sam)
        let after = try await sam.colours()
        XCTAssertEqual(after.colours[id], PersonColour(colour: automatic.colour, picked: true))
        let path = try XCTUnwrap(Bundle.main.path(forResource: "animal-05", ofType: "jpg"))
        let image = try XCTUnwrap(PlatformImage.loadFromFile(path))
        for option in [PictureChoice.letter, .face("animal-05"), .photo(image)] {
            pending.choice = option
            do {
                _ = try await store.savePortrait(pending)
                XCTFail("Replaced a newer choice")
            } catch let e as CoreRefusal { XCTAssertEqual(e.code, .recordChanged) }
        }
        let fresh = try await sam.entityPage(id, today: today)
        XCTAssertEqual(fresh.picture, "animal-01")
        var review = PortraitDraft(fresh, access: store.accessGeneration, kind: "dog")
        review.choice = .photo(image)
        let saved = try await store.savePortrait(review)
        _ = try await sam.sendFiles()
        try await deliver(sam, to: jo)
        let delivered = try await jo.entityPage(id, today: today)
        let file = try XCTUnwrap(delivered.picture)
        XCTAssertEqual(file.count, 32)
        _ = try await jo.fetchFiles()
        let bytes = try await jo.filePath(file)
        XCTAssertNotNil(PlatformImage.loadFromFile(try XCTUnwrap(bytes).path))
        try await sam.undo(XCTUnwrap(saved.entry))
        try await deliver(sam, to: jo)
        let back = try await jo.entityPage(id, today: today)
        XCTAssertEqual(back.picture, page.picture)
        try await jo.undo(XCTUnwrap(picked.entry))
        try await deliver(jo, to: sam)
        let restored = try await sam.colours()
        XCTAssertEqual(restored.colours[id], automatic)
    }

    func testRegistrationKeepsPrecisionAndOneRenewalAfterDelivery() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root, setupMailbox: true)
        let today = try XCTUnwrap(Day("2026-11-25"))
        let old = try await sam.planRegistration(today: today, expires: PartialDate("2021-03"))
        XCTAssertEqual(old.years, [2021, 2026, 2027, 2028, 2029])
        XCTAssertEqual(old.choice(3)?.selection(in: 2021), PartialDate("2027-03"))
        XCTAssertEqual(old.due, Day("2021-03-17"))
        let existing = HomeDetailValue.day(try XCTUnwrap(Day("2028-02-02")))
        let exact = try await jo.planRegistration(today: today, expires: existing.registrationExpiry)
        XCTAssertEqual(exact.due, Day("2028-01-19"))
        let year = try await jo.planRegistration(today: today, expires: PartialDate("2028"))
        XCTAssertNil(year.due)

        let draft = VehicleDraft(kind: "car", model: "Pilot", registrationMonth: 2, registrationYear: 2028)
        let plan = try await sam.planRegistration(today: today, expires: VehicleSaving.expiry(draft))
        XCTAssertEqual(plan.due, Day("2028-02-15"))
        let added = try await sam.addEntity(XCTUnwrap(VehicleSaving.add(draft)))
        try await deliver(sam, to: jo)
        let page = try await jo.entityPage(added.id, today: today)
        XCTAssertEqual(page.todos.map(\.due), [Day("2028-02-15")])
        try await sam.undo(XCTUnwrap(added.entry))
        try await deliver(sam, to: jo)
        let after = try await jo.homeLists()
        XCTAssertTrue(after.vehicles.isEmpty)
    }

    func testApplianceDatesAndReviewedUndoAcrossDevices() async throws {
        struct Example: Decodable {
            struct Answers: Decodable {
                let today: Day
                let last: CareHistory?
                let filterMonths: Int?
                let monthlyTests: Bool?
            }
            let kind: String
            let details: [String: CoreValue]
            let choices: Answers
            let state: AppliancePlan.State
            let tasks: [AppliancePlan.Step]
        }
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, _) = try await makePair(in: root, setupMailbox: true)
        let file = try XCTUnwrap(Bundle(for: DevicePairTests.self).url(forResource: "appliance", withExtension: "json"))
        let examples = try CoreJSON.decoder.decode([Example].self, from: Data(contentsOf: file))
        XCTAssertEqual(examples.count, 15)
        for sample in examples {
            let new = NewEntity(name: "Hall", fields: .appliance(ApplianceFields(kind: .set(sample.kind))))
            let a = sample.choices
            let answers = ApplianceChoices(today: a.today, last: a.last, filterMonths: a.filterMonths,
                                           monthlyTests: a.monthlyTests ?? false)
            let plan = try await sam.planAppliance(new, with: AddedWith(details: sample.details), choices: answers)
            XCTAssertEqual(plan.state, sample.state)
            XCTAssertEqual(plan.tasks, sample.tasks)
        }
        let lists = try await sam.homeLists()
        XCTAssertTrue(lists.appliances.isEmpty)
        let day = try XCTUnwrap(Day("2028-01-31"))
        var draft = ApplianceDraft(kind: "furnace")
        draft.filterSize = "16 × 25 × 1"
        draft.filterChange = .oneToThree
        let input = ApplianceInput(draft: draft, today: day, access: 1)
        let plan = try await input.read(sam)
        let review = ReviewedAppliance(input: input, plan: plan)
        let id = String(repeating: "4", count: 32)
        let (new, extra) = try XCTUnwrap(review.addition(draft, today: day, id: id))
        XCTAssertEqual(extra.todos.count, 1)
        XCTAssertEqual(extra.todos.first?.note, "Filter: 16 × 25 × 1")
        XCTAssertTrue(review.lines.first?.line.contains("February 29, 2028") == true)
        XCTAssertNil(review.addition(draft, today: day.adding(days: 1), id: id))
        draft.filterSize = "20 × 25 × 1"
        XCTAssertNil(review.addition(draft, today: day, id: id))
        let result = try await sam.addEntity(new, with: extra, token: "furnace")
        try await deliver(sam, to: jo)
        let page = try await jo.entityPage(result.id, today: day)
        XCTAssertEqual(page.todos.map(\.due), [Day("2028-02-29")])
        try await sam.undo(XCTUnwrap(result.entry))
        try await deliver(sam, to: jo)
        let after = try await jo.homeLists()
        XCTAssertTrue(after.appliances.isEmpty)
    }

    func testReviewedVisitsTasksAndSuppliesAcrossDevices() async throws {
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let (sam, jo, joStatus) = try await makePair(in: root)
        let day = try XCTUnwrap(Day("2024-08-30"))
        let due = try XCTUnwrap(Day("2024-09-01"))
        let car = try await sam.addEntity(NewEntity(name: "The Honda", fields: .vehicle(VehicleFields(kind: .set("car"))))).id
        for (title, length) in [("Oil change", "P6M"), ("Tyres", "P12M")] {
            let every = try XCTUnwrap(Length(length))
            _ = try await sam.addTodo(NewTodo(title: title, about: [car], timing: .repeats(every: every, firstDue: due)))
        }
        func history(_ core: Core) async throws -> ServiceHistory {
            let page = try await core.entityPage(car, today: day)
            return try XCTUnwrap(page.service)
        }
        let initial = try await history(sam)
        let choices = try XCTUnwrap(initial.reminders)
        XCTAssertEqual(choices.count, 2)
        let task = try XCTUnwrap(choices.first { $0.title == "Oil change" })
        let visit = MaintenanceAction.trackedVisit(car, visit: ServiceDraft(
            work: ["oil_change", "tire_rotation"], on: PartialDate(day.description),
            odometer: 0, unit: "mi", note: nil, complete: [task]))
        let save = try await sam.maintenance(visit)
        // A fresh editor knows only the entity and current access, no request or callback.
        let status = try await sam.status()
        let reopened = Core(runner: sam.runner, accessRevision: try XCTUnwrap(status.accessRevision))
        let pending = try await reopened.serviceDelivery(car)
        let original = try XCTUnwrap(pending)
        guard case .committed(let proof) = original.outcome else { return XCTFail("Missing saved visit") }
        XCTAssertEqual(proof.entry, save.entry)
        XCTAssertEqual(proof.id, save.id)
        XCTAssertEqual(original.service.complete, [task])
        let retry = try await reopened.maintenance(.trackedVisit(car, visit: original.service, delivery: original.delivery))
        try await reopened.acknowledgeService(car, delivery: original.delivery)
        let resolved = try await reopened.serviceDelivery(car)
        XCTAssertNil(resolved)
        XCTAssertEqual(retry.repeated, true)
        XCTAssertEqual(retry.id, save.id)
        XCTAssertEqual(retry.entry, save.entry)
        try await deliver(sam, to: jo)
        let remote = try await history(jo)
        XCTAssertEqual(remote.records.map(\.work).sorted(), ["oil_change", "tire_rotation"])
        XCTAssertTrue(remote.records.allSatisfy { $0.odometer == 0 && $0.unit == "mi" })
        XCTAssertEqual(remote.reminders?.first { $0.id == task.id }?.due, Day("2025-02-28"))
        XCTAssertEqual(remote.reminders?.first { $0.id != task.id }?.due, due)
        try await sam.undo(XCTUnwrap(save.entry))
        try await deliver(sam, to: jo)
        let restored = try await history(jo)
        XCTAssertTrue(restored.records.isEmpty)
        XCTAssertEqual(Set(restored.reminders ?? []), Set(choices))

        let month = ServiceDraft(work: ["oil_change"], on: PartialDate("2024-06"), odometer: 43000, unit: "km", note: "Oil")
        let first = try await sam.maintenance(.log(car, visit: month))
        try await deliver(sam, to: jo)
        let samHistory = try await history(sam)
        let joHistory = try await history(jo)
        let before = try XCTUnwrap(samHistory.records.first)
        let opened = try XCTUnwrap(joHistory.records.first)
        XCTAssertEqual(before, opened)
        XCTAssertEqual(before.id, first.id)
        let correction = ServiceDraft(work: [opened.work], on: PartialDate("2024"), odometer: nil, unit: nil, note: "Corrected")
        _ = try await jo.maintenance(.correct(try ReviewedService(opened), on: car, visit: correction))
        try await deliver(jo, to: sam)
        do {
            _ = try await sam.maintenance(.remove(try ReviewedService(before)))
            XCTFail("A stale removal succeeded")
        } catch let error as CoreRefusal {
            XCTAssertEqual(error.code, .recordChanged)
        }
        let latest = try await history(sam)
        let reviewed = try XCTUnwrap(latest.records.first)
        XCTAssertEqual(reviewed.note, "Corrected")
        XCTAssertEqual(reviewed.on, PartialDate("2024"))
        XCTAssertNil(reviewed.unit)
        XCTAssertNil(reviewed.odometer)
        let author = try await sam.whoSet(table: "service", row: reviewed.id, column: "note")
        XCTAssertEqual(author?.by?.entity, try XCTUnwrap(joStatus.person))
        let removal = try await sam.maintenance(.remove(try ReviewedService(reviewed)))
        try await deliver(sam, to: jo)
        let removed = try await history(jo)
        XCTAssertTrue(removed.records.isEmpty)
        try await sam.undo(XCTUnwrap(removal.entry))
        try await deliver(sam, to: jo)
        let afterUndo = try await history(jo)
        XCTAssertEqual(afterUndo.records.first?.note, "Corrected")

        let furnace = NewEntity(name: "Furnace", fields: .appliance(ApplianceFields(kind: .set("furnace"))))
        let heater = try await sam.addEntity(furnace).id
        let blank = try await sam.entityPage(heater, today: day)
        let pair = try XCTUnwrap(blank.supplies?.first)
        XCTAssertNil(pair.item)
        XCTAssertEqual(pair.locationDetail, "filter_location")
        XCTAssertTrue(blank.typedUnfilled.contains { $0.id == pair.detail })
        XCTAssertTrue(blank.typedUnfilled.contains { $0.id == pair.locationDetail })
        _ = try await sam.setDetail(heater, key: "filter_location", value: .text("Hall closet"))
        try await deliver(sam, to: jo)
        let placed = try await jo.entityPage(heater, today: day)
        XCTAssertEqual(placed.typed.first { $0.id == pair.locationDetail }?.value.text, "Hall closet")
        XCTAssertNil(placed.supplies?.first?.item)
        let destinations = try await sam.familyLists()
        XCTAssertEqual(destinations.map(\.name), ["Groceries"])
        XCTAssertEqual(destinations.first?.made, false)
        _ = try await sam.setDetail(heater, key: "filter_size", value: .text("16x25x1"))
        try await deliver(sam, to: jo)
        let list = try await sam.familyList()
        func order() async throws -> MaintenanceAction {
            let page = try await sam.entityPage(heater, today: day)
            let supply = try XCTUnwrap(page.supplies?.first { $0.detail == "filter_size" })
            return .restock(heater, detail: supply.detail, item: try XCTUnwrap(supply.item), list: list.id)
        }
        let picked = try await order()
        _ = try await jo.setDetail(heater, key: "filter_size", value: .text("16x20x1"))
        try await deliver(jo, to: sam)
        do {
            _ = try await sam.maintenance(picked)
            XCTFail("A stale order succeeded")
        } catch let error as CoreRefusal {
            XCTAssertEqual(error.code, .outOfRange)
        }
        let empty = try await sam.familyList()
        XCTAssertTrue(empty.toGet.isEmpty)
        _ = try await sam.maintenance(order())
        try await deliver(sam, to: jo)
        let items = try await jo.familyList()
        XCTAssertEqual(items.toGet.map(\.text), ["Air filter 16x20x1"])
        let kept = try await jo.entityPage(heater, today: day)
        XCTAssertEqual(kept.typed.first { $0.id == pair.locationDetail }?.value.text, "Hall closet")
    }
}
