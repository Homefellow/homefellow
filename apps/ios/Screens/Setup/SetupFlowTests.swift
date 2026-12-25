import EventKit
import os
import SwiftUI
import XCTest
@testable import Homefellow

/// The core as the preview holds it, with two things the real core does that setup depends on: a saving command
/// delivered again with the same id is answered from its record, and a call can be made to fail (or to succeed
/// with its answer lost) to see what setup does next. Every call's name is recorded.
final class ScriptedRunner: CoreRunner, @unchecked Sendable {
    var folder: URL? { nil }
    private let inner: PreviewRunner
    private let lock = NSLock()
    private var replies: [String: Data] = [:]
    private(set) var names: [String] = []
    /// Each call's fields, in order.
    private(set) var fields: [[String: Any]] = []
    /// After `forget_household`, the phone has no household.
    private var forgotten = false
    /// A command name, and which of its calls (1 for the first) fails before it runs.
    var failBefore: (String, Int)?
    /// A command name, and which of its calls runs but has its answer lost.
    var loseAnswer: (String, Int)?
    private var counts: [String: Int] = [:]
    /// How long a round takes.
    var syncDelay: Duration = .zero
    var syncReply: String?
    var movingDevices: [DeviceInfo]?
    var codeRegistered: Bool?

    init(empty: Bool) { inner = PreviewRunner(empty: empty) }

    func run(_ json: Data) async -> Data {
        let fields = (try? JSONSerialization.jsonObject(with: json) as? [String: Any]) ?? [:]
        let name = fields["do"] as? String ?? ""
        let id = fields["id"] as? String
        let (n, recorded): (Int, Data?) = lock.withLock {
            names.append(name)
            self.fields.append(fields)
            counts[name, default: 0] += 1
            return (counts[name]!, id.flatMap { replies[$0] })
        }
        if let recorded { return recorded }
        if name == "sync", let syncReply { return Data(syncReply.utf8) }
        if name == "sync", syncDelay > .zero { try? await Task.sleep(for: syncDelay) }
        if let (f, at) = failBefore, f == name, at == n { return Data(#"{"ok":false,"error":"offline","message":"scripted"}"#.utf8) }
        let reply: Data
        switch name {
        case "forget_household":
            lock.withLock { forgotten = true }
            reply = Data(#"{"ok":true,"state":"not_set_up","device":"de000000000000000000000000000001","unsent":0}"#.utf8)
        case "status" where lock.withLock({ forgotten }):
            reply = Data(#"{"ok":true,"state":"not_set_up","device":"de000000000000000000000000000001","unsent":0}"#.utf8)
        case "devices" where movingDevices != nil:
            let rows = movingDevices?.map { device in
                ["device": device.device, "person": device.person ?? "", "adult": device.adult,
                 "this_device": device.thisDevice] as [String: Any]
            } ?? []
            reply = (try? JSONSerialization.data(withJSONObject: ["ok": true, "devices": rows])) ?? Data()
        case "status" where codeRegistered != nil:
            let original = await inner.run(json)
            var status = (try? JSONSerialization.jsonObject(with: original) as? [String: Any]) ?? [:]
            status["has_recovery_code"] = codeRegistered
            reply = (try? JSONSerialization.data(withJSONObject: status)) ?? Data()
        case "set_recovery": reply = Data(#"{"ok":true,"words":"one two three"}"#.utf8)
        case "remove": reply = Data(#"{"ok":true}"#.utf8)
        default: reply = await inner.run(json)
        }
        if let id { lock.withLock { replies[id] = reply } }
        if let (f, at) = loseAnswer, f == name, at == n { return Data(#"{"ok":false,"error":"no_answer","message":"scripted"}"#.utf8) }
        return reply
    }

    func count(_ name: String) -> Int { lock.withLock { names.filter { $0 == name }.count } }
    /// The fields of the last call by this name.
    func last(_ name: String) -> [String: Any]? { lock.withLock { Array(zip(names, fields)).last { $0.0 == name }?.1 } }
}

/// What setup does at its edges: the turn to the week stopped half way, a phone with no household after a refusal,
/// a joiner and the household's "New events go to", and moving out's order.
@MainActor
final class SetupFlowTests: XCTestCase {
    func testRefusedSharingDoesNotStartCalendarReads() async {
        let runner = ScriptedRunner(empty: false)
        runner.failBefore = ("set_shown_as", 1)
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let key = "work"
        do {
            try await store.calendars.setSharing(key, .busyOnly)
            XCTFail("Setup must stay open for a retry")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .offline) }
        XCTAssertEqual(runner.count("set_shown_as"), 1)
        XCTAssertFalse(store.calendars.switchedOn.contains(key))
        XCTAssertEqual(runner.count("shown_as"), 0)
        XCTAssertEqual(runner.count("take_calendar_reading"), 0)
    }

    func testAnUnconfirmedSettingNeverBecomesEverything() async throws {
        let runner = ScriptedRunner(empty: false)
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let key = "work"
        let calendars = store.calendars
        try await calendars.setSharing(key, .busyOnly)
        XCTAssertEqual(calendars.switchedOn, [key])
        XCTAssertTrue(calendars.phoneCalendars().isEmpty)
        let other = HomeStore(runner: ScriptedRunner(empty: false), preview: true)
        XCTAssertTrue(other.calendars.switchedOn.isEmpty)
        runner.failBefore = ("shown_as", 1)
        do {
            _ = try await calendars.sharingForRead(key)
            XCTFail("No sharing decision without a readable setting")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .offline) }
        let shown = try await calendars.sharingForRead(key)
        XCTAssertEqual(shown, .busyOnly)
        runner.loseAnswer = ("set_shown_as", 2)
        do {
            try await calendars.setSharing(key, .off)
            XCTFail("No confirmation on lost reply")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .noAnswer) }
        let paused = try await calendars.sharingForRead(key)
        XCTAssertEqual(paused, .off)
        XCTAssertTrue(calendars.switchedOn.isEmpty)
        XCTAssertEqual(runner.count("take_calendar_reading"), 0)
        try await calendars.setSharing(key, .off)
        XCTAssertTrue(calendars.switchedOn.isEmpty)
    }

    func testCalendarLinksAreRememberedOnlyAfterConfirmation() async throws {
        let runner = ScriptedRunner(empty: false)
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let links = ["local": PhoneCalendars.Connection(calendar: "shared", senderName: "Jo")]
        runner.failBefore = ("link_local_calendar", 1)
        do {
            try await store.calendars.confirmLinks(links)
            XCTFail("Retry should be available")
        } catch { XCTAssertEqual((error as? CoreRefusal)?.code, .offline) }
        XCTAssertTrue(store.calendars.alreadyHereKeys.isEmpty)
        try await store.calendars.confirmLinks(links)
        XCTAssertEqual(store.calendars.alreadyHereKeys, ["local"])
    }

    private func riveras() -> SetupDraft {
        var d = SetupDraft()
        d.nameHousehold("The Riveras")
        d.addMe("Sam")
        d.setPicture(d.me!.id, nil)
        for name in ["Jo", "Eli"] {
            d.addPerson(name)
            let id = d.cast.last!.id
            d.setRole(id, name == "Eli" ? "child" : "adult"); d.setPicture(id, nil)
        }
        d.thatsEveryone()
        d.answerPets(true); d.addPet("Biscuit"); d.setPetKind(d.cast.last!.id, "dog"); d.setPicture(d.cast.last!.id, nil)
        d.answerMorePets(false); d.answerCars(false)
        return d
    }

    private func names(_ store: HomeStore) async -> [String] {
        let lists = (try? await store.read { try await $0.homeLists() }) ?? .empty
        return (lists.people + lists.animals).map(\.name)
    }

    func testATurnStoppedHalfWayResumesAndAddsNobodyTwice() async throws {
        let runner = ScriptedRunner(empty: true)
        let store = HomeStore(runner: runner, preview: true)
        var draft = riveras()
        let before = await names(store)
        func added(_ name: String, _ now: [String]) -> Int { now.filter { $0 == name }.count - before.filter { $0 == name }.count }
        // Eli's add is saved but its answer is lost, so `applied` never hears of it: the window the token closes.
        runner.loseAnswer = ("add_entity", 2)
        do {
            try await SetupApply.run(draft, store: store, mailbox: "https://m.example") { draft.applied = $0 }
            XCTFail("the lost answer should stop the turn")
        } catch {}
        XCTAssertEqual(draft.applied.count, 2, "Sam and Jo are in; Eli's answer was lost")
        try await SetupApply.run(draft, store: store, mailbox: "https://m.example") { draft.applied = $0 }
        let all = await names(store)
        XCTAssertEqual(added("Eli", all), 1, "the retry is the same save: one Eli, \(all)")
        XCTAssertEqual(added("Jo", all), 1, "Jo isn't added again, \(all)")
        XCTAssertEqual(added("Biscuit", all), 1, "\(all)")
        XCTAssertEqual(runner.count("start"), 1, "a phone that belongs isn't started again")
        XCTAssertEqual(runner.last("start")?["setup_children"] as? Bool, true)
        XCTAssertEqual(runner.count("set_household_app"), 0, "a retry never re-enables an app")
        let home = try await store.read { try await $0.household() }
        XCTAssertTrue(home.listsEnabled)
        XCTAssertTrue(home.choresEnabled)
        XCTAssertEqual(runner.count("set_recovery"), 0, "setup makes no recovery code: it's made when Show is tapped on Today's offer or in Settings")
        XCTAssertTrue(store.setupUnderway, "setup stays up once the household exists")
    }

    func testTheStarterIsLeftToTheCoreAsAGrownUp() async throws {
        let runner = ScriptedRunner(empty: true)
        let store = HomeStore(runner: runner, preview: true)
        let draft = riveras()
        try await SetupApply.run(draft, store: store, mailbox: "https://m.example") { _ in }
        // The core's start records Sam as a grown-up who lives here; with no painted face there's nothing to change.
        XCTAssertEqual(runner.count("change_entity"), 0)
    }

    func testAFailedStartLeavesNothingBehind() async {
        let runner = ScriptedRunner(empty: true)
        runner.failBefore = ("start", 1)
        let store = HomeStore(runner: runner, preview: true)
        store.finishSetup()
        let draft = riveras()
        do {
            try await SetupApply.run(draft, store: store, mailbox: "https://m.example") { _ in }
            XCTFail("the start was refused")
        } catch {}
        await SetupModel.leaveNothingBehind(store)
        await store.refresh()
        XCTAssertEqual(store.phase, .notSetUp)
        XCTAssertFalse(store.setupUnderway, "nothing to come back to")
        XCTAssertEqual(runner.count("add_entity"), 0)
    }

    func testAStartTheMailboxHeldBackSaysHowLongNotThatItNeedsAConnection() throws {
        let now = try XCTUnwrap(CoreRefusal.mailboxTime("2026-12-03T10:00:00Z"))
        // The core's refusal as it comes: the staging mailbox's per-network limit on starts (`too_many_tries`).
        func waiting(_ at: String?) -> CoreRefusal {
            let retry = at.map { ", \"retry_after\": \"\($0)\"" } ?? ""
            let reply = Data("{\"ok\": false, \"error\": \"wait_until\", \"message\": \"too many tries\", \"detail\": {\"error\": \"too_many_tries\"\(retry)}}".utf8)
            do { try Core.check(reply) } catch let refusal as CoreRefusal { return refusal } catch {}
            XCTFail("refused")
            return CoreRefusal(code: .other, message: "", mailboxSaid: nil, looksLike: nil)
        }
        XCTAssertEqual(SetupApply.startFailure(waiting("2026-12-03T10:39:30.000Z"), now: now), "Too many tries. Try again in 40 minutes.")
        XCTAssertEqual(SetupApply.startFailure(waiting("2026-12-03T10:00:45.000Z"), now: now), "Too many tries. Try again in 45 seconds.")
        XCTAssertEqual(SetupApply.startFailure(waiting(nil), now: now), "Too many tries. Try again in a minute.")
        XCTAssertEqual(SetupApply.startFailure(waiting("2026-12-03T09:59:00.000Z"), now: now), "Too many tries. Try again in a minute.")
        // No connection is still said as such.
        for code in [RefusalCode.offline, .noAnswer, .noMailbox] {
            XCTAssertEqual(SetupApply.startFailure(CoreRefusal(code: code, message: "", mailboxSaid: nil, looksLike: nil), now: now), SetupApply.needsConnection)
        }
        // The mailbox's own refusals as for saving.
        XCTAssertEqual(SetupApply.startFailure(CoreRefusal(code: .refused, message: "", mailboxSaid: "upgrade_required", looksLike: nil), now: now),
                       "Update Homefellow to keep your home up to date.")
        XCTAssertEqual(SetupApply.startFailure(CoreRefusal(code: .refused, message: "", mailboxSaid: "full", looksLike: nil), now: now),
                       "That didn't work. Try again.")
    }

    func testLostStatusAfterAdmissionKeepsTheSavedStepUntilWeKnow() async {
        let runner = ScriptedRunner(empty: false)
        runner.loseAnswer = ("status", 1)
        let store = HomeStore(runner: runner, preview: true)
        store.beginSetup()
        store.setupStep = "week:calendars"
        await SetupModel.leaveNothingBehind(store)
        XCTAssertTrue(store.setupUnderway)
        XCTAssertEqual(store.setupStep, "week:calendars")
        await store.refresh()
        XCTAssertEqual(store.phase, .member)
        XCTAssertEqual(store.setupStep, "week:calendars")
        XCTAssertEqual(runner.count("start"), 0)
    }

    func testARefusedJoinLeavesThePhoneBeforeAHousehold() async {
        let store = HomeStore(runner: ScriptedRunner(empty: true), preview: true)
        // As if an earlier build had begun setup before a join that was then refused.
        store.beginSetup()
        store.setupStep = "week:calendars"
        await SetupModel.leaveNothingBehind(store)
        await store.refresh()
        XCTAssertFalse(store.setupUnderway)
        XCTAssertNil(SetupModel.stage(for: store.setupStep, phase: store.phase, underway: store.setupUnderway),
                     "reopened, the phone shows the first screen, not a week with no household")
    }

    func testAStepIsRestoredOnlyWithAHousehold() {
        XCTAssertNil(SetupModel.stage(for: "week:invite", phase: .notSetUp, underway: true))
        XCTAssertNil(SetupModel.stage(for: "week:invite", phase: .member, underway: false))
        XCTAssertEqual(SetupModel.stage(for: "week:invite", phase: .member, underway: true), .week)
        XCTAssertEqual(SetupModel.stage(for: "join:hi", phase: .member, underway: true), .join)
        XCTAssertEqual(SetupModel.stage(for: nil, phase: .member, underway: true), .join)
    }

    func testAJoinerIsNeverAskedWhereNewEventsGo() {
        XCTAssertNil(CalendarsFlow.step(after: .choose, asksWhereNewEventsGo: false), "joining ends after choosing")
        XCTAssertEqual(CalendarsFlow.step(after: .choose, asksWhereNewEventsGo: true), .newEvents)
    }

    private let movingPerson = "5a1e0000000000000000000000000002"

    private func review(_ runner: ScriptedRunner, checked: Set<String> = ["d1"], adult: Bool = false) -> MoveOutReview {
        let devices = ["d1", "d2"].map {
            DeviceInfo(device: $0, thisDevice: false, name: nil, person: movingPerson, adult: adult,
                       joinedAt: nil, removedAt: nil, lastEntryAt: nil)
        }
        runner.movingDevices = devices
        return MoveOutReview(person: movingPerson, devices: devices, checked: checked)
    }

    func testMovingOutChangesTheCodeThenRemovesThenMarks() async throws {
        let runner = ScriptedRunner(empty: false)
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let start = runner.names.count
        let words = try await MovingOut.run(store: store, review: review(runner, checked: ["d1", "d2"]), unlock: { true })
        let calls = runner.names[start...].filter { ["set_recovery", "remove", "change_entity"].contains($0) }
        XCTAssertEqual(Array(calls), ["set_recovery", "remove", "remove", "change_entity"])
        XCTAssertEqual(words?.count, 24, "Only the final, registered words are shown")
    }

    func testNoNewRecoveryWordsWithoutFaceIDOrThePasscode() async throws {
        let runner = ScriptedRunner(empty: false)
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        // Use different words, Make one: nothing is made while the unlock isn't given.
        let refused = try await RecoveryCodePage.newWords(store: store, unlock: { false })
        XCTAssertNil(refused)
        XCTAssertEqual(runner.count("set_recovery"), 0, "no new words behind a lock that wasn't opened")
        let made = try await RecoveryCodePage.newWords(store: store, unlock: { true })
        XCTAssertEqual(made, ["one", "two", "three"])
        XCTAssertEqual(runner.count("set_recovery"), 1)
        // Someone moving out: nothing done, and no words, until it's given.
        let moving = try await MovingOut.run(store: store, review: review(runner), unlock: { false })
        XCTAssertNil(moving)
        XCTAssertEqual(runner.count("set_recovery"), 1)
        XCTAssertEqual(runner.count("remove"), 0)
        XCTAssertEqual(runner.count("change_entity"), 0)
    }

    func testRecoveryUnlockCannotBeReusedAfterAPersonChange() async throws {
        for moving in [false, true] {
            let runner = ScriptedRunner(empty: false)
            let store = HomeStore(runner: runner, preview: true)
            await store.refresh()
            let start = store.accessGeneration
            let jo = "5a1e0000000000000000000000000002"
            func unlockAfterHandoff() async -> Bool {
                do {
                    _ = try await Core(runner: runner).setDevicePerson(jo, newName: nil, change: true)
                    await store.refresh()
                    return true
                } catch {
                    XCTFail("Could not reassign the preview device")
                    return false
                }
            }
            let words: [String]?
            if moving {
                words = try await MovingOut.run(store: store, review: review(runner), unlock: unlockAfterHandoff)
            } else {
                words = try await RecoveryCodePage.newWords(store: store, unlock: unlockAfterHandoff)
            }
            XCTAssertEqual(store.status?.person, jo)
            XCTAssertGreaterThan(store.accessGeneration, start)
            XCTAssertNil(words)
            for name in ["set_recovery", "recovery_words", "remove", "change_entity"] {
                XCTAssertEqual(runner.count(name), 0, name)
            }
        }
    }

    func testMovingOutWithAnAdultRegistersTheFirstCodeOnlyWhenNeeded() async throws {
        for registered in [false, true] {
            let runner = ScriptedRunner(empty: false)
            runner.codeRegistered = registered
            let store = HomeStore(runner: runner, preview: true)
            await store.refresh()
            let plan = review(runner, adult: true)
            let words = try await MovingOut.run(store: store, review: plan, unlock: { true })
            let calls = runner.names.filter { ["set_recovery", "remove", "recovery_words", "change_entity"].contains($0) }
            XCTAssertEqual(calls, (registered ? [] : ["set_recovery"]) + ["remove", "recovery_words", "change_entity"])
            XCTAssertEqual(runner.last("remove")?["device"] as? String, "d1")
            XCTAssertEqual(words?.count, 24)
        }
    }

    func testMovingOutStopsAtAnUnknownOrFailedRegistration() async {
        for known in [false, true] {
            let runner = ScriptedRunner(empty: false)
            if known { runner.codeRegistered = false }
            let store = HomeStore(runner: runner, preview: true)
            await store.refresh()
            runner.failBefore = ("set_recovery", 1)
            do {
                _ = try await review(runner, adult: true).finish(in: store)
                XCTFail("No code registered")
            } catch {}
            XCTAssertEqual(runner.count("set_recovery"), known ? 1 : 0)
            XCTAssertEqual(runner.count("remove"), 0)
            XCTAssertEqual(runner.count("change_entity"), 0)
        }
    }

    func testMovingOutWaitsForConfirmedWordsBeforeMarking() async {
        let runner = ScriptedRunner(empty: false)
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        runner.failBefore = ("recovery_words", 1)
        do {
            _ = try await review(runner).finish(in: store)
            XCTFail("No words returned")
        } catch {}
        XCTAssertEqual(runner.count("remove"), 1)
        XCTAssertEqual(runner.count("change_entity"), 0)
    }

    func testMissingDeviceListStopsMovingOutBeforeRotatingTheCode() async {
        let runner = ScriptedRunner(empty: false)
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        runner.failBefore = ("devices", runner.count("devices") + 1)
        do {
            _ = try await MovingOut.run(store: store, review: review(runner), unlock: { true })
            XCTFail("The list of devices was unavailable")
        } catch {}
        for name in ["set_recovery", "remove", "change_entity"] {
            XCTAssertEqual(runner.count(name), 0, name)
        }
    }

    func testAFailedRemovalStopsBeforeMarking() async {
        let runner = ScriptedRunner(empty: false)
        runner.failBefore = ("remove", 1)
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        do {
            _ = try await MovingOut.run(store: store, review: review(runner), unlock: { true })
            XCTFail("the removal was refused")
        } catch {}
        XCTAssertEqual(runner.count("remove"), 1)
        XCTAssertEqual(runner.count("change_entity"), 0, "Jo isn't marked as moved out while her phone still belongs")
    }


    // MARK: Joining first, saying who after

    func testJoiningSaysNoOneAndWaitsOnWhichOneAreYou() async throws {
        let runner = ScriptedRunner(empty: true)
        let store = HomeStore(runner: runner, preview: true)
        store.finishSetup()
        try await Joining.join(store: store, invite: "hf1-abcd-efgh-6874")
        let sent = runner.last("join") ?? [:]
        XCTAssertEqual(sent["person_later"] as? Bool, true)
        XCTAssertNil(sent["person"]); XCTAssertNil(sent["name"])
        XCTAssertTrue(store.setupUnderway)
        XCTAssertEqual(store.setupStep, "join:which")
        await store.refresh()
        XCTAssertEqual(SetupModel.stage(for: store.setupStep, phase: store.phase, underway: store.setupUnderway), .join)
        XCTAssertEqual(SetupModel.joinStep("join:which"), .which, "closed at the question, opened on it")
        XCTAssertEqual(runner.count("add_entity"), 0, "nobody is made by joining")
    }

    func testARefusedJoinBeginsNothing() async {
        let runner = ScriptedRunner(empty: true)
        runner.failBefore = ("join", 1)
        let store = HomeStore(runner: runner, preview: true)
        store.finishSetup()
        do {
            try await Joining.join(store: store, invite: "hf1-abcd-efgh-6874")
            XCTFail("the join was refused")
        } catch {}
        XCTAssertFalse(store.setupUnderway)
        XCTAssertNil(store.setupStep)
    }

    func testTheAnswerIsSetDevicePersonAndMakesNoOneElse() async throws {
        let runner = ScriptedRunner(empty: false)
        let store = HomeStore(runner: runner, preview: true)
        let jo = try await Joining.answer(store: store, person: "5a1e0000000000000000000000000002", name: nil)
        XCTAssertEqual(jo, "5a1e0000000000000000000000000002")
        XCTAssertEqual(runner.last("set_device_person")?["person"] as? String, "5a1e0000000000000000000000000002")
        let nora = try await Joining.answer(store: store, person: nil, name: "Nora")
        XCTAssertEqual(nora, "5a1e0000000000000000000000000004")
        XCTAssertEqual(runner.last("set_device_person")?["name"] as? String, "Nora")
        XCTAssertEqual(runner.count("add_entity"), 0, "someone new is the core's to add, with the phone, in one save")
    }

    func testTheAnswersAreGrownUpsOrChildrenByThePhone() {
        let people = PreviewRiveras(empty: false).people
        XCTAssertEqual(JoinScreen.answers(people, childsDevice: false).map(\.name), ["Sam", "Jo"])
        let sam = people.first { $0.name == "Sam" }!.id, jo = people.first { $0.name == "Jo" }!.id
        XCTAssertEqual(JoinScreen.answers(people, childsDevice: true, withPhones: [sam, jo]).map(\.name), ["Eli", "Nora"])
        // A child marked as a grown-up by mistake, with no phone, can still be found on a child's device.
        XCTAssertEqual(JoinScreen.answers(people, childsDevice: true, withPhones: [sam]).map(\.name), ["Jo", "Eli", "Nora"])
        XCTAssertTrue(JoinScreen.downAsGrownUp("Jonah").hasPrefix("Jonah is down as a grown-up."))
    }

    // MARK: Calendar authorization during setup

    /// iOS can still report "not asked" immediately after permission is granted, and the
    /// app comes back to the front in that moment. Full access already seen isn't taken back by it, or the first
    /// reading is skipped and the week stays empty until the app is opened again.
    func testFullAccessIsNotTakenBackByTheMomentAfterThePrompt() {
        XCTAssertEqual(PhoneCalendars.access(.notDetermined, was: .full), .full)
        XCTAssertEqual(PhoneCalendars.access(.notDetermined, was: .notAsked), .notAsked)
        XCTAssertEqual(PhoneCalendars.access(.fullAccess, was: .notAsked), .full)
        XCTAssertEqual(PhoneCalendars.access(.denied, was: .full), .denied, "turned off in Settings is taken back")
        XCTAssertEqual(PhoneCalendars.access(.writeOnly, was: .full), .addOnly)
    }

    func testTheCalendarSheetsFitWhatTheyShow() {
        XCTAssertEqual(CalendarsFlow.detents(step: .choose, wanted: 500, largeText: false, connect: [.medium]), [.fraction(0.5)],
                       "the list never taller than half the screen, so the week above fills in view")
        XCTAssertEqual(CalendarsFlow.detents(step: .newEvents, wanted: 200, largeText: false, connect: [.medium]), [.height(224)])
        XCTAssertEqual(CalendarsFlow.detents(step: .connect, wanted: 250, largeText: false, connect: [.height(280)]), [.height(274)], "the first step fits its words")
        XCTAssertEqual(CalendarsFlow.detents(step: .connect, wanted: nil, largeText: false, connect: [.height(280)]), [.height(280)])
        XCTAssertEqual(CalendarsFlow.detents(step: .newEvents, wanted: nil, largeText: false, connect: [.medium]), [.medium])
        XCTAssertEqual(CalendarsFlow.detents(step: .choose, wanted: 500, largeText: true, connect: [.medium]), [.large])
        XCTAssertEqual(InviteContent.detents(wanted: 300, largeText: false), [.height(324)])
    }

    func testRecoveryWordsTypedTogetherSpreadAcrossTheBoxes() {
        let empty = Array(repeating: "", count: 24)
        let three = RecoverScreen.spread("save own Burden", at: 0, into: empty)
        XCTAssertEqual(Array(three.words.prefix(4)), ["save", "own", "burden", ""])
        XCTAssertEqual(three.next, 3)
        let space = RecoverScreen.spread("save ", at: 4, into: empty)
        XCTAssertEqual(space.words[4], "save")
        XCTAssertEqual(space.next, 5, "a space after a word goes on to the next box")
        let typing = RecoverScreen.spread("sav", at: 4, into: empty)
        XCTAssertEqual(typing.words[4], "sav")
        XCTAssertNil(typing.next)
        let atTheEnd = RecoverScreen.spread("tunnel predict extra", at: 22, into: empty)
        XCTAssertEqual(Array(atTheEnd.words.suffix(2)), ["tunnel", "predict"])
        XCTAssertEqual(atTheEnd.next, 23)
    }

    func testTheLostPhoneIsTheOldOneAfterARecovery() {
        let old = DeviceInfo(device: "d1", thisDevice: false, name: "Nell's iPhone", person: "p1", adult: true, joinedAt: 1, removedAt: nil, lastEntryAt: nil)
        let tom = DeviceInfo(device: "d2", thisDevice: false, name: "Tom's iPhone", person: "p2", adult: true, joinedAt: 2, removedAt: nil, lastEntryAt: nil)
        XCTAssertEqual(PhonesWords.name(old, recovered: true, me: "p1", myName: "Nell"), "Nell's old iPhone")
        XCTAssertEqual(PhonesWords.name(tom, recovered: true, me: "p1", myName: "Nell"), "Tom's iPhone")
        XCTAssertEqual(PhonesWords.name(old, recovered: false, me: "p1", myName: "Nell"), "Nell's iPhone")
    }

    func testTheRecoveryCodeSaysWhoMadeIt() {
        let day = { (_: Date) in "November 23" }
        XCTAssertEqual(RecoveryMade.line(nil, otherGrownUpPhones: ["Nell's iPhone"], day: day), "It was made before this \(PlatformDevice.word) joined.")
        XCTAssertEqual(RecoveryMade.line(.init(here: true, at: .now), otherGrownUpPhones: [], day: day), "It was made on this \(PlatformDevice.word) on November 23.")
        XCTAssertEqual(RecoveryMade.line(.init(here: false, at: .now), otherGrownUpPhones: ["Nell's iPhone"], day: day),
                       "It was made on Nell's iPhone on November 23.")
        XCTAssertEqual(RecoveryMade.line(.init(here: false, at: .now), otherGrownUpPhones: ["Nell's iPhone", "Tom's iPad"], day: day),
                       "It was made on another grown-up's phone on November 23.")
    }

    /// The core says who made the code, even one made before this device joined (`recovery_made`): "Sam made it on
    /// November 23.".
    func testTheRecoveryCodeSaysWhoMadeItFromTheCore() async throws {
        let store = HomeStore(runner: PreviewRunner(empty: false), preview: true)
        let made = try await store.read { try await $0.recoveryMade() }
        XCTAssertEqual(made?.on, Day("2026-11-23"))
        XCTAssertEqual(RecoveryMade.line(made), "Sam made it on November 23.")
        let unnamed = RecoveryMaker(device: "d1", deviceName: "Sam's iPhone", by: Whom(entity: "p1", name: nil), at: Moment(.now), on: Day("2026-11-23"))
        XCTAssertEqual(RecoveryMade.line(unnamed), "It was made on Sam's iPhone on November 23.")
        // No day from the household's zone: the moment's own day.
        let at = Moment(Day("2026-11-23")!.start(in: .gmt).addingTimeInterval(12 * 3600))
        XCTAssertEqual(RecoveryMade.line(RecoveryMaker(device: "d1", by: Whom(entity: "p1", name: "Jo"), at: at), zone: .gmt),
                       "Jo made it on November 23.")
        // The core can't say: the page falls back on what this phone noted.
        XCTAssertNil(RecoveryMade.line(nil as RecoveryMaker?))
    }

    func testRecoveringSaysNoOneSoThereIsNoSecondSam() async throws {
        let runner = ScriptedRunner(empty: true)
        let store = HomeStore(runner: runner, preview: true)
        store.finishSetup()
        try await Joining.recover(store: store, mailbox: "https://m.example", words: "one two three")
        let sent = runner.last("recover") ?? [:]
        XCTAssertEqual(sent["person_later"] as? Bool, true)
        XCTAssertNil(sent["name"], "no name before the household is in: no second Sam")
        XCTAssertEqual(store.setupStep, "join:which", "then the same question as joining")
    }

    func testForgettingTheHouseholdGoesBackToBeforeThereIsOne() async throws {
        let runner = ScriptedRunner(empty: false)
        let store = HomeStore(runner: runner, preview: true)
        store.beginSetup()
        try await Joining.forget(store: store)
        XCTAssertEqual(runner.count("forget_household"), 1)
        XCTAssertEqual(store.phase, .notSetUp)
        XCTAssertFalse(store.setupUnderway)
        XCTAssertEqual(SetupModel.shared.stage, .start)
    }

    // MARK: The frame's decision

    func testAPhoneWithItsPersonStillToSayIsInSetupWhateverSetupSays() {
        XCTAssertTrue(RootView.showsSetup(phase: .member, setupUnderway: false, personNeeded: true, lookingAs: false),
                      "setup marked finished, the person not said: still the question, never the tabs")
        XCTAssertTrue(RootView.showsSetup(phase: .member, setupUnderway: true, personNeeded: false, lookingAs: false))
        XCTAssertFalse(RootView.showsSetup(phase: .member, setupUnderway: false, personNeeded: false, lookingAs: false), "the tabs")
        XCTAssertTrue(RootView.showsSetup(phase: .notSetUp, setupUnderway: false, personNeeded: false, lookingAs: false))
        XCTAssertTrue(RootView.showsSetup(phase: .recovering(refused: false), setupUnderway: false, personNeeded: false, lookingAs: false))
        XCTAssertFalse(RootView.showsSetup(phase: .removed, setupUnderway: true, personNeeded: true, lookingAs: false), "a removed phone has its own screen")
        XCTAssertEqual(SetupModel.stage(for: nil, phase: .member, underway: false, personNeeded: true), .join, "setup opens on joining's question")
        XCTAssertNil(SetupModel.stage(for: "week:invite", phase: .member, underway: false, personNeeded: false))
    }

    func testTheJoinedNoticeSaysWhoJoinedWhat() {
        XCTAssertEqual(JoinedNotices.words(device: "Jo's iPhone", household: "The Riveras"), "Jo's iPhone joined the Riveras.")
        XCTAssertEqual(JoinedNotices.words(device: nil, household: nil), "A new phone joined your home.")
    }

    func testAWordNotOnTheListIsFoundAndRecoverGoesToTheFirst() {
        var words = Array(repeating: "abandon", count: 24)
        XCTAssertEqual(RecoverScreen.notOnTheList(words), [])
        words[5] = "dairy"
        words[17] = "Zoo "
        words[20] = "notaword"
        XCTAssertEqual(RecoverScreen.notOnTheList(words), [5, 20], "Zoo is on the list, whatever its case and spaces")
        words[3] = ""
        XCTAssertEqual(RecoverScreen.notOnTheList(words).first, 5, "an empty box is empty, not wrong")
    }

    // MARK: Keeping in step while open

    private func keepingStore(_ runner: ScriptedRunner) async -> HomeStore {
        let store = HomeStore(runner: runner, preview: true)
        store.keepsInStepInPreview = true
        store.inFront = true
        store.keepInStepEvery = .milliseconds(60)
        await store.refresh()
        return store
    }

    func testAnOpenPhoneKeepsInStepOnItsOwnAndStopsBehind() async throws {
        let runner = ScriptedRunner(empty: false)
        let store = await keepingStore(runner)
        store.keepInStep()
        try await Task.sleep(for: .milliseconds(450))
        let running = runner.count("sync")
        XCTAssertGreaterThanOrEqual(running, 3, "rounds on its own while in front: \(running)")
        store.inFront = false
        store.stopKeepingInStep()
        try await Task.sleep(for: .milliseconds(100))
        let stopped = runner.count("sync")
        try await Task.sleep(for: .milliseconds(300))
        XCTAssertEqual(runner.count("sync"), stopped, "none in the background")
    }

    func testAPushOnlyWakesTheCurrentStoreAndReportsWhatItCollected() async {
        let original = WakingDelegate.store
        defer { WakingDelegate.store = original }
        let delegate = AppDelegate()
        func push(_ payload: [AnyHashable: Any]) async -> UIBackgroundFetchResult {
            await withCheckedContinuation { result in
                delegate.application(UIApplication.shared, didReceiveRemoteNotification: payload) { result.resume(returning: $0) }
            }
        }

        WakingDelegate.store = nil
        let closed = await push([:])
        XCTAssertEqual(closed, .noData)

        let runner = ScriptedRunner(empty: false)
        let store = await keepingStore(runner)
        WakingDelegate.store = store
        let before = store.revision
        let empty = await push(["received": ["untrusted"]])
        XCTAssertEqual(empty, .noData)
        XCTAssertEqual(store.revision, before)
        XCTAssertEqual(runner.count("sync"), 1)

        runner.syncReply = #"{"ok":true,"sent":[],"received":["entry-from-sync"],"events":[],"stopped":null}"#
        let updated = await push([:])
        XCTAssertEqual(updated, .newData)
        XCTAssertEqual(store.revision, before + 1)
        XCTAssertEqual(runner.count("sync"), 2)
    }

    func testARoundThatBringsNothingChangesNothingOnScreen() async throws {
        let runner = ScriptedRunner(empty: false)
        let store = await keepingStore(runner)
        let before = store.revision
        let changed = OSAllocatedUnfairLock(initialState: false)
        withObservationTracking {
            _ = store.lists; _ = store.todayTodos; _ = store.status; _ = store.household; _ = store.phase; _ = store.connection
        } onChange: { changed.withLock { $0 = true } }
        await store.syncNow()
        await store.syncNow()
        XCTAssertEqual(store.revision, before, "nothing brought, nothing to read again")
        XCTAssertFalse(changed.withLock { $0 }, "no value the screens watch was set again, so nothing redraws")
    }

    func testCatchingUpEndsEvenIfASlowRoundFails() async {
        let runner = ScriptedRunner(empty: false)
        runner.syncDelay = .milliseconds(2400)
        runner.failBefore = ("sync", 1)
        let store = await keepingStore(runner)
        let previous = store.connection
        let lastSuccess = store.lastCaughtUp
        let changed = expectation(description: "Catching up appears during the wait")
        withObservationTracking {
            _ = store.connection
        } onChange: { changed.fulfill() }

        await store.syncNow()
        await fulfillment(of: [changed], timeout: 1)
        XCTAssertEqual(store.connection, previous)
        XCTAssertEqual(store.lastCaughtUp, lastSuccess)
        XCTAssertEqual(runner.count("fetch_files"), 0)
    }

    func testAStoppedOrUnreadableRoundCannotSignalSuccessOrFetchFiles() async {
        let runner = ScriptedRunner(empty: false)
        let store = await keepingStore(runner)
        let lastSuccess = store.lastCaughtUp
        runner.syncReply = #"{"ok":true,"sent":[],"received":[],"stopped":{"reason":"maintenance","retry_after_secs":45}}"#
        await store.syncNow()
        XCTAssertEqual(store.syncAdvisory, .maintenance(retryAfterSeconds: 45))
        runner.syncReply = #"{"ok":true,"sent":[],"received":[],"stopped":{}}"#
        await store.syncNow()
        XCTAssertEqual(store.syncAdvisory, .maintenance(retryAfterSeconds: 45))
        XCTAssertEqual(store.lastCaughtUp, lastSuccess)
        XCTAssertEqual(runner.count("send_files"), 0)
        XCTAssertEqual(runner.count("fetch_files"), 0)
        runner.syncReply = nil
        await store.syncNow()
        XCTAssertNil(store.syncAdvisory)
        XCTAssertNotNil(store.lastCaughtUp)
        XCTAssertEqual(runner.count("send_files"), 1)
        XCTAssertEqual(runner.count("fetch_files"), 1)
    }

    func testAMembershipChangeAloneIsWorthReadingAgain() {
        XCTAssertTrue(SyncReport(events: [.init(type: "joined")]).brought, "Jo's phone joined: Invite Jo goes at once")
        XCTAssertTrue(SyncReport(received: ["e"]).brought)
        XCTAssertFalse(SyncReport().brought)
        XCTAssertFalse(SyncReport(events: [.init(type: "gap")]).brought)
    }

    func testTheWaitBacksOffWhileTheMailboxDoesntAnswer() {
        var wait = KeepInStepPace.every
        for _ in 0..<10 { wait = KeepInStepPace.next(after: true, current: wait) }
        XCTAssertEqual(wait, KeepInStepPace.longest, "doubles up to five minutes")
        XCTAssertEqual(KeepInStepPace.next(after: false, current: wait), KeepInStepPace.every, "back to every 20 seconds once it answers")
        XCTAssertTrue(SyncReport(stopped: SyncStop(reason: "no_answer")).unanswered)
    }

    func testAPullDownDuringARoundWaitsForWhatTheNextBrings() async throws {
        let runner = ScriptedRunner(empty: false)
        let store = await keepingStore(runner)
        runner.syncDelay = .milliseconds(200)
        let first = Task { await store.syncNow() }
        try await Task.sleep(for: .milliseconds(50))
        await store.syncNow()
        XCTAssertEqual(runner.count("sync"), 2, "the pull-down returned only after the round it asked for")
        await first.value
    }

    func testSubscribedCalendarsComeLastInTheOneList() {
        let cal = { (n: String, a: String) in PhoneCalendar(key: n, name: n, account: a, colour: nil, canAdd: true) }
        let groups: [(account: String, calendars: [PhoneCalendar])] = [
            ("Default", [cal("Calendar", "Default")]), ("Subscribed Calendars", [cal("US Holidays", "Subscribed Calendars")]), ("iCloud", [cal("Family", "iCloud")]),
        ]
        XCTAssertEqual(CalendarsFlow.ordered(groups).map(\.account), ["Default", "iCloud", "Subscribed Calendars"])
    }

    // MARK: Calendar projection

    func testHomefellowsBirthdayGivesWayToTheCalendarsOwn() async throws {
        // DevicePairTests exercises the matching and nonmatching calendar rows
        // on two real stores. Setup must ask for that same display projection.
        let runner = ScriptedRunner(empty: false)
        let zone = try XCTUnwrap(TimeZone(identifier: "America/Chicago"))
        let start = Day.today(in: zone)
        let agenda = try await Core(runner: runner).agenda(
            from: Moment(start.start(in: zone)), to: Moment(start.adding(days: 7).start(in: zone)))
        let fields = try XCTUnwrap(runner.fields.last)
        XCTAssertEqual(runner.names.last, "agenda")
        XCTAssertEqual(fields["for_display"] as? Bool, true)
        XCTAssertEqual(fields["include_cancelled"] as? Bool, false)
        XCTAssertEqual(fields["include_gone"] as? Bool, false)
        // The preview's own Nora birthday has no corresponding calendar event.
        XCTAssertEqual(agenda.items.filter { $0.madeBy == "person.birthday_event" }.map(\.title), ["Nora's birthday"])
    }

    func testTheLikelyAnswerComesFirst() {
        let people = PreviewRiveras(empty: false).people
        let jo = people.first { $0.name == "Jo" }!.id, sam = people.first { $0.name == "Sam" }!.id
        let split = JoinScreen.orderedAnswers(people, childsDevice: false, withPhones: [sam])
        XCTAssertEqual(split.first.map(\.id), [jo], "the invite is most likely for Jo, who has no phone")
        XCTAssertEqual(split.hasPhone.map(\.id), [sam], "Sam, who has one, under Already has a phone")
    }

    func testTheLinesSayWhoTheyAreAndNoBirthday() {
        var d = SetupDraft()
        d.nameHousehold("The Riveras"); d.addMe("Sam")
        XCTAssertEqual(d.line(for: d.me!), "That's you.")
        d.setPicture(d.me!.id, nil)
        d.addPerson("Eli"); let eli = d.cast.last!.id
        d.setRole(eli, "child")
        XCTAssertEqual(d.line(for: d.member(eli)!), "A child.")
        XCTAssertEqual(d.beat, .picture(eli), "who they are, then their picture")
    }

    // MARK: The design audit

    func testSetupEndsAfterTheInviteWithNoRecoveryCodeStep() {
        XCTAssertEqual(WeekScreen.step(after: .calendars, joining: false), .week)
        XCTAssertEqual(WeekScreen.step(after: .week, joining: false), .invite)
        XCTAssertEqual(WeekScreen.step(after: .apps, joining: false), .invite)
        XCTAssertEqual(WeekScreen.step(after: .invite, joining: false), .ending, "setup ends after the invite")
        XCTAssertEqual(WeekScreen.step(after: .week, joining: true), .ending, "a joining phone has no apps step or invite")
    }

    func testTheRecoveryCodeIsMadeOnlyWhenTheHouseholdHasNone() {
        XCTAssertTrue(RecoveryCodeContent.makesACode(wordsWaiting: false, householdHasOne: false), "Show on Today's offer makes the first one")
        XCTAssertFalse(RecoveryCodeContent.makesACode(wordsWaiting: false, householdHasOne: true), "never a new one behind the household's back")
        XCTAssertFalse(RecoveryCodeContent.makesACode(wordsWaiting: true, householdHasOne: true), "the words waiting are shown")
        XCTAssertFalse(RecoveryCodeContent.makesACode(wordsWaiting: false, householdHasOne: nil), "An unknown status never rotates the key")
        XCTAssertEqual(RecoveryCodePage.noCodeYet, "No recovery code yet")
    }

    func testEveryStepShowsItsButtonFromTheStart() {
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .household, typed: "", people: 0)?.title, "Next")
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .household, typed: "", people: 0)?.enabled, false, "there, disabled, until there's a name")
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .household, typed: "The Okafors", people: 0)?.enabled, true)
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .you, typed: "", people: 0)?.enabled, false)
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .whoElse, typed: "", people: 1)?.title, "It's just me")
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .whoElse, typed: "Jo", people: 1)?.title, "Add Jo")
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .petName, typed: "", people: 2)?.enabled, false)
        XCTAssertNil(MeetFamilyRules.nameButton(beat: .pets, typed: "", people: 2))
    }

    func testTheNextCircleSaysYouThenWhoElseThenGoes() {
        XCTAssertEqual(MeetFamilyRules.nextCircleLabel(beat: .household, meAdded: false, everyoneSaid: false, typed: ""), "You")
        XCTAssertEqual(MeetFamilyRules.nextCircleLabel(beat: .you, meAdded: false, everyoneSaid: false, typed: ""), "You")
        XCTAssertEqual(MeetFamilyRules.nextCircleLabel(beat: .whoElse, meAdded: true, everyoneSaid: false, typed: ""), "Who else?")
        XCTAssertEqual(MeetFamilyRules.nextCircleLabel(beat: .whoElse, meAdded: true, everyoneSaid: false, typed: "Jo"), "Jo")
        XCTAssertNil(MeetFamilyRules.nextCircleLabel(beat: .pets, meAdded: true, everyoneSaid: true, typed: ""), "gone after That's everyone")
        XCTAssertNil(MeetFamilyRules.nextCircleLabel(beat: .moreCars, meAdded: true, everyoneSaid: true, typed: ""), "not under the car")
        XCTAssertEqual(MeetFamilyRules.nextCircleLabel(beat: .petName, meAdded: true, everyoneSaid: true, typed: "Pepper"), "Pepper")
    }

    func testOnlyTheDaysThatChangedFillIn() {
        let today = Day(year: 2026, month: 11, day: 23)!
        let days = (0..<7).map { today.adding(days: $0) }
        XCTAssertEqual(WeekScreen.changedDays(days, before: [:], after: [:]), [])
    }

    // MARK: Back and forward navigation

    func testBackAndNextGoOneStepAtATimeWithWhatWasSaidKept() {
        var d = SetupDraft()
        d.nameHousehold("Teh Jonsens"); d.addMe("Jo")
        XCTAssertEqual(d.beat, .picture(d.me!.id))
        d.back(); XCTAssertEqual(d.beat, .you, "from your picture, Back is And you?")
        d.back(); XCTAssertEqual(d.beat, .household)
        d.nameHousehold("Jonsens")
        XCTAssertEqual(d.beat, .you, "Next from the name is the next step, not a jump to Who else")
        XCTAssertEqual(d.me?.name, "Jo", "what was said is kept")
        d.addMe("Jo"); XCTAssertEqual(d.people.count, 1, "never a second Jo")
        d.setPicture(d.me!.id, nil)
        XCTAssertEqual(d.beat, .whoElse)
        d.back(); XCTAssertEqual(d.beat, .picture(d.me!.id), "from Who else, Back is your picture")
        d.setPicture(d.me!.id, nil)
        d.addPerson("Kyel"); let k = d.cast.last!.id
        d.back()
        XCTAssertEqual(d.beat, .whoElse); XCTAssertNil(d.member(k), "someone just added comes off the page")
        XCTAssertEqual(d.typedBack, "Kyel", "their name goes back in the field")
    }

    func testANameIsChangedNotRemoved() {
        var d = SetupDraft()
        d.nameHousehold("The Hartleys"); d.addMe("Alex"); d.setPicture(d.me!.id, nil)
        d.addPerson("Kyel"); let k = d.cast.last!.id; d.setRole(k, "child"); d.setPicture(k, nil)
        d.edit(k); d.startRename(k)
        XCTAssertEqual(d.beat, .rename(k))
        d.rename(k, "Kyle")
        XCTAssertEqual(d.member(k)?.name, "Kyle"); XCTAssertEqual(d.beat, .whoElse); XCTAssertNil(d.editing)
        d.thatsEveryone(); d.answerPets(false); d.answerCars(true); d.addCar("The Hond"); let car = d.cast.last!.id; d.setCarKind(car, "car")
        d.startRename(car); d.rename(car, "The Honda")
        XCTAssertEqual(d.member(car)?.name, "The Honda"); XCTAssertEqual(d.beat, .moreCars)
        d.edit(car); d.setCarKind(car, nil)
        XCTAssertEqual(d.member(car)?.kindWord, "car", "Skip while changing a car keeps it a car")
    }

    func testAGrownUpsLineIsAsAChilds() {
        var d = SetupDraft()
        d.nameHousehold("The Hartleys"); d.addMe("Alex"); d.setPicture(d.me!.id, nil)
        d.addPerson("Sam"); let sam = d.cast.last!.id; d.setRole(sam, "adult"); d.setPicture(sam, nil)
        XCTAssertEqual(d.line(for: d.member(sam)!), "A grown-up.")
        d.edit(sam)
        XCTAssertEqual(d.beat, .role(sam), "tapping someone opens who they are, then their picture")
    }

    func testADraftSavedMidBirthdayCarriesOnAtThePicture() throws {
        var d = SetupDraft()
        d.nameHousehold("The Riveras"); d.addMe("Sam")
        var j = try XCTUnwrap(JSONSerialization.jsonObject(with: try JSONEncoder().encode(d)) as? [String: Any])
        j["beat"] = ["birthday": ["_0": d.me!.id]]
        j["resume"] = ["birthday": ["_0": d.me!.id]]
        j["applied"] = [d.me!.id: String(repeating: "a", count: 32)]
        j["laterField"] = true
        let old = try JSONSerialization.data(withJSONObject: j)
        let back = try JSONDecoder().decode(SetupDraft.self, from: old)
        XCTAssertEqual(back.beat, .picture(d.me!.id))
        XCTAssertEqual(back.me?.name, "Sam")
        XCTAssertEqual(back.resume, .picture(d.me!.id))
        XCTAssertEqual(back.applied[d.me!.id], String(repeating: "a", count: 32))
        let saved = try JSONEncoder().encode(back)
        XCTAssertFalse(String(decoding: saved, as: UTF8.self).contains("birthday"))
        XCTAssertEqual(try JSONDecoder().decode(SetupDraft.self, from: saved), back)
    }

    func testTheEndIsSaidToBeNearWithoutACount() {
        XCTAssertEqual(MeetFamilyRules.nearTheEnd(.pets), "Two quick ones, then your week.")
        XCTAssertEqual(MeetFamilyRules.nearTheEnd(.cars), "Last one, then your week.")
        XCTAssertNil(MeetFamilyRules.nearTheEnd(.whoElse))
    }

    // MARK: The calendar screen

    func testThePreviewIsTheFamilysOwnWeek() {
        let today = Day(year: 2026, month: 11, day: 24)!
        let nell = CalendarPreview.Someone(id: "n", name: "Nell", child: false)
        let bea = CalendarPreview.Someone(id: "b", name: "Bea", child: true)
        let mango = CalendarPreview.Someone(id: "m", name: "Mango", child: false)
        let family = CalendarPreview.events(people: [nell, bea], pets: [mango], today: today)
        XCTAssertEqual(family.count, 2, "a small week")
        XCTAssertEqual(family.first { $0.title == "Football" }?.who, ["b"], "the child's football is the child's")
        XCTAssertTrue(family.contains { $0.title == "Mango to the vet" })
        XCTAssertTrue(family.allSatisfy { $0.day > today }, "the coming days")
        let solo = CalendarPreview.events(people: [nell], pets: [], today: today)
        XCTAssertEqual(solo.map(\.who), [["n"], ["n"]], "one person still gets a week of their own")
    }

    func testTheSourcesStartWithThisIPhoneOnly() {
        XCTAssertEqual(CalendarSource.offered, [.thisPhone], "nothing shows that doesn't work yet")
        XCTAssertTrue(CalendarSource.thisPhone.line.contains("Google"), "a Google calendar on the phone is said to be there")
    }
}
