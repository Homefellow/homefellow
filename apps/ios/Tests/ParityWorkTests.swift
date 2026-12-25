import SwiftUI
import UIKit
import XCTest
@testable import Homefellow

/// The parity pass on the iPhone and iPad: each behaviour
/// added or changed there, checked here.
@MainActor
final class ParityWorkTests: XCTestCase {
    private func status(waiting: Bool?, hasCode: Bool?) -> DeviceStatus {
        var s = DeviceStatus(state: .member, household: "h", adult: true, device: "d", person: nil, unsent: 0, mailbox: nil)
        s.recoveryWaiting = waiting
        s.hasRecoveryCode = hasCode
        return s
    }

    func testUnverifiedStarStopsAMergeWithoutCombiningPeople() {
        let refusal = CoreRefusal(code: RefusalCode(word: "chore_origin_unknown"), message: "internal",
                                  mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(refusal.code, .choreOriginUnknown)
        XCTAssertEqual(refusal.words(for: .saving),
                       "These people are still separate. We couldn't verify where some chore stars came from. Let your devices catch up, then review the chore chart.")
    }

    // MARK: The device named for the device

    func testSentencesNameTheDeviceTheyAreOn() {
        XCTAssertEqual(PlatformDevice.word(forModel: "iPad13,4"), "iPad")
        XCTAssertEqual(PlatformDevice.word(forModel: "iPhone15,2"), "iPhone")
        XCTAssertEqual(PlatformDevice.word(forModel: "arm64"), "iPhone")
        XCTAssertEqual(PlatformDevice.phoneWord(for: "iPhone"), "phone")
        XCTAssertEqual(PlatformDevice.phoneWord(for: "iPad"), "iPad")
        // The tests run on an iPhone simulator.
        XCTAssertEqual(PlatformDevice.word, UIDevice.current.userInterfaceIdiom == .pad ? "iPad" : "iPhone")
        XCTAssertEqual(SetupWords.scanLine(otherGrownUps: ["Jo"], child: false, device: "iPhone"), "Jo scans this with their iPhone's camera.")
        XCTAssertEqual(SetupWords.scanLine(otherGrownUps: ["Jo"], child: false, device: "iPad"), "Jo scans this with their phone's camera.")
        XCTAssertEqual(SetupWords.scanLine(otherGrownUps: [], child: false, device: "iPad"), "Scan this with the other phone's camera.")
        // The sentences themselves, on each device: never "this phone" on an iPad.
        XCTAssertEqual(NearWords.refillQuestion("", device: "iPhone"), "Bring this phone up to date?")
        XCTAssertEqual(NearWords.refillQuestion("", device: "iPad"), "Bring this iPad up to date?")
        XCTAssertEqual(NearWords.refillQuestion("Jo's iPhone", device: "iPad"), "Bring Jo's iPhone up to date?")
        XCTAssertTrue(NearWords.waitingLine(device: "iPhone").hasSuffix("Keep Homefellow open on the other phone, and on this one."))
        XCTAssertTrue(NearWords.waitingLine(device: "iPad").hasSuffix("Keep Homefellow open on the other phone, and on this iPad."))
        XCTAssertEqual(NearWords.waitingLine, NearWords.waitingLine(device: PlatformDevice.word))
        XCTAssertEqual(NearWords.ownCodeLabel(device: "iPhone"), "This phone's code")
        XCTAssertEqual(NearWords.ownCodeLabel(device: "iPad"), "This iPad's code")
        XCTAssertEqual(PlatformDevice.thisOne(for: "iPhone"), "this one")
        XCTAssertEqual(PlatformDevice.thisOne(for: "iPad"), "this iPad")
        let hello = CoreRefusal(code: .badHello, message: "", mailboxSaid: nil, looksLike: nil).words(for: .recovering)
        XCTAssertEqual(hello, "That isn't a phone \(PlatformDevice.thisOne(for: PlatformDevice.word)) can add. Try again side by side.")
        // A device not yet named is never called an iPhone.
        XCTAssertEqual(NearWords.otherDevice(nil), "another phone")
        XCTAssertEqual(NearWords.otherDevice("Jo's iPad"), "Jo's iPad")
        let unnamed = DeviceInfo(device: "d3", thisDevice: false, name: nil, person: "p1", adult: true, joinedAt: 3, removedAt: nil, lastEntryAt: nil)
        XCTAssertEqual(PhonesWords.name(unnamed, recovered: false, me: nil, myName: nil), "A phone")
        XCTAssertEqual(PhonesWords.name(unnamed, recovered: true, me: "p1", myName: "Nell"), "Nell's old phone")
        XCTAssertEqual(PhonesWords.unnamed(nil), "A phone")
        // Who made the recovery code, when the core can't say, names the device it's on.
        XCTAssertEqual(RecoveryMade.line(nil, otherGrownUpPhones: [], day: { _ in "" }), "It was made before this \(PlatformDevice.word) joined.")
    }

    // MARK: Recovery code

    func testTheRecoveryCodePageUsesTheGuidesWords() {
        XCTAssertEqual(RecoveryCodePage.title, "Recovery code")
        XCTAssertEqual(RecoveryCodePage.noCodeLine, "If every phone is lost, its 24 words bring your home back.")
        XCTAssertEqual(RecoveryCodePage.hasOne, "Your household has a recovery code.")
        XCTAssertEqual(RecoveryCodePage.makeNew, "Make a new code")
        XCTAssertEqual(RecoveryCodePage.makeNewQuestion, "Make a new recovery code? The old 24 words stop working, for everyone.")
        XCTAssertTrue(RecoveryCodePage.newWarning.hasPrefix("Making a new one stops the old words working, for everyone"))
        XCTAssertTrue(RecoveryCodePage.opensOnWords(status(waiting: true, hasCode: true)), "words not yet kept are shown first")
        XCTAssertFalse(RecoveryCodePage.opensOnWords(status(waiting: false, hasCode: true)))
    }

    func testSettingsNudgesUntilTheWordsAreKept() {
        XCTAssertTrue(RecoveryNudge.shows(status(waiting: nil, hasCode: false)), "no code yet")
        XCTAssertTrue(RecoveryNudge.shows(status(waiting: true, hasCode: true)), "made here, not kept")
        XCTAssertFalse(RecoveryNudge.shows(status(waiting: false, hasCode: true)), "kept")
        XCTAssertFalse(RecoveryNudge.shows(nil))
    }

    func testRefusedWordsSayBothWhatMayHaveHappened() {
        let r = CoreRefusal(code: .recoveryRefused, message: "", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(r.words(for: .recovering), "These words don't open a household. If someone made a new code, ask them for an invite.")
    }

    // MARK: Settings

    func testOnlyAnIPadCanBeSomeonesFamilyScreen() {
        XCTAssertTrue(ScreenMode.canBeOne(idiom: .pad))
        XCTAssertFalse(ScreenMode.canBeOne(idiom: .phone))
    }

    /// Tablets and frames only: an iPhone a grown-up made the household's still keeps the app, and another
    /// person's iPhone offers neither the Family screen switch nor "Shared by the household".
    func testASharedIPhoneIsNeverAFamilyScreen() {
        XCTAssertFalse(ScreenMode.shows(role: "shared", familyScreen: true, idiom: .phone))
        XCTAssertFalse(ScreenMode.shows(role: "child", familyScreen: true, idiom: .phone))
        XCTAssertTrue(ScreenMode.shows(role: "shared", familyScreen: false, idiom: .pad))
        XCTAssertTrue(ScreenMode.shows(role: "grown_up", familyScreen: true, idiom: .pad))
        XCTAssertFalse(ScreenMode.shows(role: "grown_up", familyScreen: false, idiom: .pad))
    }

    /// Use the core's device kind (`device_type` in `devices`), not the device's name: another phone or a computer has
    /// no Family screen switch or "Shared by the household"; a tablet, a frame, or one that never said may.
    func testAnotherPhoneOrComputerIsNeverAFamilyScreenByItsKind() {
        XCTAssertTrue(ScreenMode.neverAScreen(deviceType: "phone"))
        XCTAssertTrue(ScreenMode.neverAScreen(deviceType: "computer"))
        XCTAssertFalse(ScreenMode.neverAScreen(deviceType: "tablet"))
        XCTAssertFalse(ScreenMode.neverAScreen(deviceType: "frame"))
        XCTAssertFalse(ScreenMode.neverAScreen(deviceType: "unknown"))
        XCTAssertFalse(ScreenMode.neverAScreen(deviceType: nil))
    }

    /// The core's `not_a` on a device's settings (a phone or computer made a family screen) has its own words.
    func testAPhoneMadeAFamilyScreenIsRefusedInWords() {
        let notA = CoreRefusal(code: .notA, message: "", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(notA.wordsForDeviceSettings(), "Only a tablet or a frame can be a family screen.")
        let other = CoreRefusal(code: .childsDevice, message: "", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(other.wordsForDeviceSettings(), other.words(for: .saving))
    }

    // MARK: What kind of device this is (device_type)

    func testTheCoreIsToldThisIsAPhoneOrATablet() {
        XCTAssertEqual(PlatformDevice.coreDeviceType(forWord: "iPhone"), "phone")
        XCTAssertEqual(PlatformDevice.coreDeviceType(forWord: "iPad"), "tablet")
        XCTAssertEqual(PlatformDevice.coreDeviceType(forWord: "Mac"), "computer")
        XCTAssertEqual(PlatformDevice.coreDeviceType, UIDevice.current.userInterfaceIdiom == .pad ? "tablet" : "phone")
    }

    /// Start, join, recover (with the words or the kept key) and side-by-side join (someone's or shared) each send
    /// `device_type` when given, and nothing when not (an older caller).
    func testEveryWayInSaysTheDevicesKind() async {
        let runner = KindRunner()
        let core = Core(runner: runner)
        let url = URL(fileURLWithPath: "/tmp/copy")
        _ = try? await core.startHousehold(mailbox: "m", household: "The Riveras", yourName: "Sam", deviceName: "Sam's iPhone",
                                           timeZone: "America/Chicago", weekStarts: "sunday", deviceType: "phone")
        _ = try? await core.join(invite: "i", deviceName: "iPhone", deviceType: "phone")
        _ = try? await core.join(invite: "i", person: nil, newName: "Jo", deviceName: "iPhone", deviceType: "phone")
        _ = try? await core.recover(mailbox: "m", words: "w", deviceName: "iPhone", deviceType: "tablet")
        _ = try? await core.recover(mailbox: "m", words: "w", person: nil, newName: "Jo", deviceName: "iPhone", deviceType: "phone")
        _ = try? await core.recoverWithKeptKey(mailbox: "m", household: "h", person: nil, newName: nil, deviceName: "iPad", adultsDevice: true, deviceType: "tablet")
        _ = try? await core.joinNear(inviteSealed: "s", path: url, person: nil, newName: nil, deviceName: "iPhone", deviceType: "phone")
        _ = try? await core.joinNearShared(inviteSealed: "s", path: url, deviceName: "The kitchen screen", deviceType: "tablet")
        XCTAssertEqual(runner.sent.map { $0["do"] as? String }, ["start", "join", "join", "recover", "recover", "recover", "join_near", "join_near"])
        XCTAssertEqual(runner.sent.map { $0["device_type"] as? String }, ["phone", "phone", "phone", "tablet", "phone", "tablet", "phone", "tablet"])
        runner.sent = []
        _ = try? await core.join(invite: "i", deviceName: "iPhone")
        _ = try? await core.joinNearShared(inviteSealed: "s", path: url, deviceName: "The kitchen screen")
        XCTAssertTrue(runner.sent.allSatisfy { $0["device_type"] == nil })
    }

    /// `devices` reads each device's kind; `set_device_type` returns what this device's row says now.
    func testDevicesReadTheirKind() async throws {
        let runner = KindRunner()
        runner.thisType = "unknown"
        let core = Core(runner: runner)
        let devices = try await core.devices()
        XCTAssertEqual(devices.map(\.deviceType), ["unknown", "tablet"])
        XCTAssertTrue(PlatformDevice.needsToSayType(devices))
        let said = try await core.setDeviceType("phone")
        XCTAssertEqual(said, "phone")
        XCTAssertEqual(runner.sent.last?["device_type"] as? String, "phone")
    }

    /// On launch, a device whose own row reads `unknown` says its kind once; one that has said, or an older core
    /// that sends no kind, sends nothing.
    func testADeviceThatNeverSaidItsKindSaysItOnLaunch() async {
        for (type, sends) in [("unknown", true), ("phone", false), (nil, false)] as [(String?, Bool)] {
            let runner = KindRunner()
            runner.thisType = type
            let store = HomeStore(runner: runner, preview: true)
            await store.refresh()
            XCTAssertEqual(store.phase, .member)
            await store.sayDeviceTypeIfUnknown("phone")
            let set = runner.sent.filter { $0["do"] as? String == "set_device_type" }
            XCTAssertEqual(set.count, sends ? 1 : 0, "\(type ?? "nil")")
            if sends { XCTAssertEqual(set.first?["device_type"] as? String, "phone") }
        }
        XCTAssertFalse(PlatformDevice.needsToSayType([]))
    }

    // MARK: Backups (setup-joining-212)

    /// A backup that can't be loaded is said before it's offered: another household's, its maker removed, or from
    /// before the recovery words changed (the core's `current_key` false).
    func testABackupThatCantLoadIsSaidFirst() throws {
        func info(_ json: String) throws -> BackupInfo {
            try CoreJSON.decoder.decode(BackupInfo.self, from: Data(json.utf8))
        }
        let base = #""made_by": "d1", "made_at": "2026-11-23T15:04:00.000Z", "position": 4"#
        let fine = try info("{\(base), \"maker_belongs\": true, \"this_household\": true, \"current_key\": true}")
        XCTAssertEqual(fine.currentKey, true)
        XCTAssertNil(NearWords.backupCantLoad(fine))
        let earlier = try info("{\(base), \"maker_belongs\": true, \"this_household\": true, \"current_key\": false}")
        XCTAssertEqual(earlier.currentKey, false)
        XCTAssertEqual(NearWords.backupCantLoad(earlier), "This backup is from before the recovery words changed.")
        let gone = try info("{\(base), \"maker_belongs\": false, \"this_household\": true, \"current_key\": false}")
        XCTAssertEqual(NearWords.backupCantLoad(gone), NearWords.makerGone)
        let other = try info("{\(base), \"maker_belongs\": false, \"this_household\": false, \"current_key\": false}")
        XCTAssertEqual(NearWords.backupCantLoad(other), "This backup is of another household.")
        // An older core that sent no current_key leaves it to the load's own refusal.
        let older = try info("{\(base), \"maker_belongs\": true, \"this_household\": true}")
        XCTAssertNil(NearWords.backupCantLoad(older))
    }

    /// An iPad with a keyboard opens Settings with ⌘, (screen-shell-180).
    func testCommandCommaOpensSettings() {
        XCTAssertEqual(KeyboardCommands.settingsShortcut, KeyboardShortcut(",", modifiers: .command))
        let router = Router()
        router.present(.newTodo(beforeEvent: nil))
        KeyboardCommands.openSettings(router)
        XCTAssertEqual(router.sheet, .settings)
    }

    /// A shared CSV file imported opens the address book in Apps, whatever tab and pages were showing.
    func testImportingASharedCSVOpensTheAddressBook() {
        let router = Router()
        router.place = .lists
        router.homePath = [.page("5a1e0000000000000000000000000001")]
        router.openAddressBook()
        XCTAssertEqual(router.place, .apps)
        XCTAssertEqual(router.morePaths[.apps], [.contacts(ContactsRoute())])
        XCTAssertEqual(router.homePath.count, 1)
    }

    func testAnEmptyDeviceNameIsNeverSaved() {
        XCTAssertFalse(DeviceNameRule.canSave(""))
        XCTAssertFalse(DeviceNameRule.canSave("   "))
        XCTAssertTrue(DeviceNameRule.canSave("The kitchen screen"))
    }

    func testRemovingAGrownUpsDeviceFromItsPageSaysTheWordsChange() {
        XCTAssertTrue(RemovalWords.question(name: "Jo's iPhone", household: "The Riveras", adult: true).hasSuffix(NearWords.wordsChangeOnRemoval))
        XCTAssertFalse(RemovalWords.question(name: "Nora's iPad", household: "The Riveras", adult: false).contains("recovery"))
    }

    func testADevicesRoleIsSaid() {
        XCTAssertEqual(DeviceRoleWords.role(shared: true, adult: false), "Shared by the household")
        XCTAssertEqual(DeviceRoleWords.role(shared: false, adult: true), "A grown-up's own")
        XCTAssertEqual(DeviceRoleWords.role(shared: false, adult: false), "A child's own")
    }

    func testAboutSaysWhenThisDeviceLastCaughtUp() {
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        XCTAssertEqual(AboutRows.lastCaughtUp(nil, connection: .upToDate, now: now), "Not yet")
        XCTAssertEqual(AboutRows.lastCaughtUp(now.addingTimeInterval(-20), connection: .upToDate, now: now), "Just now")
        XCTAssertEqual(AboutRows.lastCaughtUp(now, connection: .notConnected, now: now), Connection.notConnected.words)
        let text = AboutRows.diagnostics(version: "0.1.0", build: "7", address: "mailbox.example", role: "grown_up", familyScreen: false, devices: 3,
                                         lastCaughtUp: "Just now")
        XCTAssertTrue(text.contains("Devices known: 3"))
        XCTAssertTrue(text.contains("Last caught up: Just now"))
        XCTAssertTrue(text.contains("Keeps up to date through: mailbox.example"), "the address, in the words its hint uses")
    }

    // MARK: Home

    func testSearchingAPetsKindOpensTheFormWithItChosen() {
        XCTAssertEqual(AddSearch.petKind("dog"), "dog")
        XCTAssertEqual(AddSearch.petKind("Kitten"), "cat")
        XCTAssertNil(AddSearch.petKind("pet"))
        let pet = AddSearch.kinds("dog").first { if case .form(.pet, _) = $0.action { true } else { false } }
        guard case .form(.pet, let kind)? = pet?.action else { return XCTFail("no pet found for dog") }
        XCTAssertEqual(kind, "dog")
    }

    func testWhoSetAFamilysOwnDetailIsAskedUnderItsKey() {
        XCTAssertEqual(HomeSaving.whoSetLine(.free("Shoe size"), type: .person)?.column, "details/free:Shoe size")
        XCTAssertEqual(HomeSaving.whoSetLine(.free("Shoe size"), type: .person)?.table, "entity")
        XCTAssertNil(HomeSaving.whoSetLine(.free(nil), type: .person))
    }

    func testAScooterHasItsDrawing() {
        XCTAssertEqual(BodyStyle(picture: "body-scooter"), .scooter)
        XCTAssertEqual(BodyStyle.of(kind: "scooter"), .scooter)
    }

    // MARK: To-dos and chores

    func testEverySixMonthsIsItsOwnChoice() {
        XCTAssertTrue(HowOften.allCases.contains { $0.length == Length(6, .months)! })
    }

    func testRewardNoticesFollowTheRemindersSettingOnAGrownUpsDevice() {
        XCTAssertTrue(RewardsTold.tells(member: true, chores: true, child: false, shared: false, reminders: true))
        XCTAssertFalse(RewardsTold.tells(member: true, chores: true, child: true, shared: false, reminders: true), "a child's device")
        XCTAssertFalse(RewardsTold.tells(member: true, chores: true, child: false, shared: true, reminders: true), "the shared screen")
        XCTAssertFalse(RewardsTold.tells(member: true, chores: true, child: false, shared: false, reminders: false), "reminders off")
        XCTAssertFalse(RewardsTold.tells(member: true, chores: false, child: false, shared: false, reminders: true), "chores off")
    }

    func testTurningChoresOffClosesAnOpenChart() {
        let router = Router()
        router.todayPath = [.chores(ChoresRoute()), .day(DayRoute(day: Day("2026-11-30")!))]
        router.homePath = [.day(DayRoute(day: Day("2026-11-30")!))]
        router.reconcileApps([.lists, .contacts, .photos])
        XCTAssertTrue(router.todayPath.isEmpty)
        XCTAssertEqual(router.homePath.count, 1)
    }

    func testNewChoreSaysWhereChildrenAreAdded() {
        XCTAssertEqual(ChoresWords.addChildrenFirst, "Add children on Home first to assign chores.")
    }

    // MARK: Ask

    func testABuildThatCantDownloadOffersOnlyAComputer() {
        XCTAssertEqual(AskWording.placesOffered(downloadAvailable: false), [.home])
        XCTAssertEqual(AskWording.placesOffered(downloadAvailable: true), [.phone, .home])
    }

    func testTurningKeepAskReadyOffStopsADownloadUnderWay() {
        XCTAssertTrue(AskWording.stopsOnKeepOff(.downloading(done: 1, total: 2)))
        XCTAssertFalse(AskWording.stopsOnKeepOff(.ready))
    }

    // MARK: Address book and Photos

    func testTheAddressBookSaysAndDoesWhatTheGuideAndAndroidDo() {
        XCTAssertEqual(ContactsWords.addressChecked(Day("2026-03-03")!), "Address checked March 3, 2026")
        XCTAssertEqual(ContactsWords.changes(["street1", "tags"]), "Changes street and tags")
        XCTAssertEqual(ContactsWords.changes(["city", "restored", "card_year"]), "Changes city, brought back and card list")
        XCTAssertNil(ContactsWords.changes([]))
        XCTAssertEqual(ContactsWords.phoneLink("(555) 010-2233")?.absoluteString, "tel:5550102233")
        XCTAssertNil(ContactsWords.phoneLink("none"))
        XCTAssertEqual(ContactsWords.emailLink(" alex@example.com ")?.absoluteString, "mailto:alex@example.com")
        XCTAssertNil(ContactsWords.emailLink("not an email"))
        let sent = CardYearChange.toggle(.sent, on: true, card: nil, today: Day("2026-12-04")!)
        XCTAssertEqual(sent.include, .set(true), "Sent puts them on the list too")
        XCTAssertEqual(sent.sentOn, .set(Day("2026-12-04")!))
    }

    func testPhotosSaysHowFarAddingHasGotAndWhatShowLeaves() {
        XCTAssertEqual(PhotosWords.addingCount(nil), "Adding…")
        XCTAssertEqual(PhotosWords.addingCount((3, 8)), "Adding 3 of 8…")
        XCTAssertEqual(PhotosWords.addingCount((1, 1)), "Adding…")
        XCTAssertEqual(PhotosWords.narrowed(shown: 4, of: 12), "4 of 12 photos")
        XCTAssertNil(PhotosWords.narrowed(shown: 12, of: 12))
        XCTAssertEqual(PhotoCollectionEditorSheet.noteExample, "Pick by December 1")
    }

    // MARK: Today, links and the family screen

    func testDirectionsGoToAppleMaps() {
        XCTAssertEqual(EventDirections.url("Maple Park")?.absoluteString, "https://maps.apple.com/?daddr=Maple%20Park")
        XCTAssertNil(EventDirections.url("  "))
    }

    func testAnInviteTappedByAMemberSaysSo() {
        XCTAssertEqual(Incoming.alreadyInWords("The Riveras"), "You're already in the Riveras.")
    }

    func testATickOnSomeonesOwnIPadIsTheirs() {
        XCTAssertEqual(ScreenHousehold.tickedBy(child: "nora", shared: true), "nora")
        XCTAssertNil(ScreenHousehold.tickedBy(child: "nora", shared: false))
    }
}

/// Records each command's fields; answers `devices` with this device (of `thisType`, left out when nil) and a
/// tablet, and `set_device_type` with what was said; the preview answers the rest.
final class KindRunner: CoreRunner, @unchecked Sendable {
    var folder: URL? { nil }
    private let inner = PreviewRunner()
    private let lock = NSLock()
    var sent: [[String: Any]] = []
    var thisType: String?

    func run(_ json: Data) async -> Data {
        let fields = (try? JSONSerialization.jsonObject(with: json) as? [String: Any]) ?? [:]
        let name = fields["do"] as? String ?? ""
        if name != "status" && name != "devices" { lock.withLock { sent.append(fields) } }
        switch name {
        case "devices":
            var me: [String: Any] = ["device": "d1", "this_device": true, "name": "Sam's iPhone", "person": NSNull(), "adult": true,
                                     "joined_at": 1, "removed_at": NSNull(), "last_entry_at": NSNull()]
            if let thisType { me["device_type"] = thisType }
            let ipad: [String: Any] = ["device": "d2", "this_device": false, "name": "Nora's iPad", "person": NSNull(), "adult": false,
                                       "joined_at": 2, "removed_at": NSNull(), "last_entry_at": NSNull(), "device_type": "tablet"]
            return try! JSONSerialization.data(withJSONObject: ["ok": true, "devices": [me, ipad]])
        case "set_device_type":
            return try! JSONSerialization.data(withJSONObject: ["ok": true, "device_type": fields["device_type"] ?? "unknown"])
        default:
            return await inner.run(json)
        }
    }
}
