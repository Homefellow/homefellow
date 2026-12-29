import Foundation
import XCTest
@testable import Homefellow

// Settings on a Mac (App/MacSettingsRules.swift and the Settings tabs): the same rows, options, defaults, rules and
// words as the iPhone's Settings, in the Mac's own window.

private func device(_ id: String, name: String?, person: RowID? = nil, adult: Bool = true, thisDevice: Bool = false,
                    removed: Bool = false, shared: Bool? = nil, node: Bool? = nil) -> DeviceInfo {
    var d = DeviceInfo(device: id, thisDevice: thisDevice, name: name, person: person, adult: adult, joinedAt: nil,
                       removedAt: removed ? 1 : nil, lastEntryAt: nil)
    d.shared = shared
    d.node = node
    return d
}

private func calendar(_ id: String, sentHere: Bool, sentBy: String? = nil, shownAs: ShownAs? = .everything, key: String? = nil,
                      removed: Bool = false) -> CalendarInfo {
    CalendarInfo(id: id, name: id, colour: nil, whose: nil, account: "iCloud", sentBy: sentBy, sentHere: sentHere, senderRemoved: removed,
                 shownAs: shownAs, readFrom: nil, readTo: nil, readAt: nil, key: key)
}

final class MacSettingsTests: XCTestCase {

    // MARK: The window

    func testTheTabsFollowTheIPhonesSectionsAndWhoIsHere() {
        XCTAssertEqual(MacSettingsTabs.all.map(MacSettingsTabs.title),
                       ["Household", "Calendars", "People and devices", "Keeping it safe", "Reminders", "Ask", "About"])
        XCTAssertEqual(MacSettingsTabs.shown(removed: false, child: true), ["household", "calendars", "people", "reminders", "ask", "about"],
                       "a child's Mac has no Recovery code")
        XCTAssertEqual(MacSettingsTabs.shown(removed: true, child: false), ["about"], "a removed Mac: its name and About")
        XCTAssertEqual(MacSettingsTabs.whoHere("Sam"), "Sam, on this Mac")
    }

    // MARK: The household

    func testEveryTimeZoneIsSearchableByNameOrCity() throws {
        let chicago = try XCTUnwrap(TimeZone(identifier: "America/Chicago"))
        let central = MacHouseholdWords.zoneName(chicago)
        XCTAssertFalse(central.contains("/"), "the system's generic name, not the identifier")
        XCTAssertTrue(MacHouseholdWords.zones(search: "Chicago").contains { $0.id == "America/Chicago" && $0.city == "Chicago" })
        XCTAssertTrue(MacHouseholdWords.zones(search: "Los Angeles").contains { $0.id == "America/Los_Angeles" }, "underscores read as spaces")
        XCTAssertEqual(MacHouseholdWords.zones(search: "").count, TimeZone.knownTimeZoneIdentifiers.compactMap(TimeZone.init(identifier:)).count)
    }

    // MARK: Calendars

    func testCalendarsAreGroupedByTheDeviceThatSendsThem() {
        let infos = [
            calendar("Family", sentHere: true, key: "k1"),
            calendar("Old", sentHere: true, shownAs: .off, key: "k2"),
            calendar("Jo work", sentHere: false, sentBy: "jo", key: "k3"),
            calendar("Swim", sentHere: false, sentBy: "jo", removed: true),
        ]
        XCTAssertEqual(MacCalendarsPage.mine(infos).map(\.id), ["Family"], "one switched off isn't sent")
        let theirs = MacCalendarsPage.theirs(infos, devices: [device("jo", name: "Jo's iPhone")])
        XCTAssertEqual(theirs.map(\.name), ["Jo's iPhone"])
        XCTAssertEqual(theirs.first?.calendars.map(\.id), ["Jo work", "Swim"])
        XCTAssertEqual(MacCalendarsPage.newEventsChoices(infos).map(\.id), ["Family", "Jo work", "Swim"], "calendars that are Off aren't offered")
        let phone = [PhoneCalendar(key: "k1", name: "Family", account: "iCloud", colour: nil, canAdd: true),
                     PhoneCalendar(key: "k3", name: "Jo work", account: "iCloud", colour: nil, canAdd: true),
                     PhoneCalendar(key: "k9", name: "Birthdays", account: "iCloud", colour: nil, canAdd: false)]
        XCTAssertEqual(MacCalendarsPage.off(phone, infos: infos).map(\.key), ["k9"], "Add a calendar lists only the ones nobody sends")
        XCTAssertEqual(MacCalendarsPage.removedLine("Sam's iPhone"), "Sam's iPhone was removed.")
        XCTAssertEqual(MacCalendarsPage.footer, "Each calendar comes from one phone, which keeps it up to date for everyone.")
    }

    // MARK: Devices

    func testTheDeviceListSaysWhoseEachIsThisMacFirst() {
        let mac = device("m", name: "Sam's Mac", person: "sam", thisDevice: true)
        let jo = device("j", name: "Jo's iPhone", person: "jo")
        let eli = device("e", name: "Eli's iPad", person: "eli", adult: false)
        let kitchen = device("k", name: "The kitchen screen", adult: false, shared: true)
        let gone = device("g", name: "Old phone", removed: true)
        XCTAssertEqual(MacDeviceRows.sorted([kitchen, jo, gone, mac, eli]).map(\.device), ["m", "e", "j", "k"])
        XCTAssertEqual(MacDeviceRows.line(mac, personName: "Sam", seen: "Here today", behind: nil), "This Mac, Sam's · Here today")
        XCTAssertEqual(MacDeviceRows.line(jo, personName: "Jo", seen: "Here 3 days ago", behind: nil), "Jo's · Here 3 days ago")
        XCTAssertEqual(MacDeviceRows.line(eli, personName: "Eli", seen: nil, behind: "Hasn't caught up since November 20"),
                       "Eli's, a child's · Hasn't caught up since November 20")
        XCTAssertEqual(MacDeviceRows.line(kitchen, personName: nil, seen: nil, behind: nil), "Shared")
        XCTAssertEqual(MacDeviceRows.whose(device("h", name: "Home hub", node: true), personName: nil), HubWords.alwaysOn)
        XCTAssertEqual(MacDeviceRows.removed("Jo's iPhone"), "Removed Jo's iPhone.")
    }

    func testAfterARecoveryTheOldDeviceIsCalledOld() {
        let old = device("o", name: "Sam's iPhone", person: "sam")
        XCTAssertEqual(MacDeviceRows.name(old, replaced: true, me: "sam", myName: "Sam"), "Sam's old iPhone")
        XCTAssertEqual(MacDeviceRows.name(old, replaced: false, me: "sam", myName: "Sam"), "Sam's iPhone")
        XCTAssertEqual(MacDeviceRows.name(device("x", name: nil), replaced: false, me: nil, myName: nil), "A phone")
    }

    func testWhoMayOpenAndRemove() {
        let jo = device("j", name: "Jo's iPhone", person: "jo")
        let hub = device("h", name: "Home hub", node: true)
        let mine = device("m", name: "Mac", thisDevice: true)
        XCTAssertTrue(MacDeviceRows.opens(jo, grownUp: true, cannotChange: false))
        XCTAssertFalse(MacDeviceRows.opens(jo, grownUp: false, cannotChange: false), "a child's Mac opens only its own and the hub's")
        XCTAssertTrue(MacDeviceRows.opens(hub, grownUp: false, cannotChange: false))
        XCTAssertTrue(MacDeviceRows.opens(mine, grownUp: false, cannotChange: false))
        XCTAssertFalse(MacDeviceRows.opens(hub, grownUp: false, cannotChange: true))
        XCTAssertEqual(MacDeviceRows.grownUpRemoves, "A grown-up can remove a phone.")
        XCTAssertEqual(MacAskFirst.removeDevice(name: "Jo's iPhone", household: "The Riveras", adult: true),
                       "Remove Jo's iPhone? It will stop getting anything new from the Riveras. What's on it already stays. If you wrote down the recovery words, they change. You can write the new ones down in Settings.")
    }

    // MARK: A device's page

    func testADevicesPageOffersWhatTheIPhonesDoes() {
        XCTAssertTrue(MacDevicePage.isPhone(named: "Jo's iPhone"))
        XCTAssertFalse(MacDevicePage.isPhone(named: "Eli's iPad"))
        XCTAssertTrue(MacDevicePage.offersShared(isThis: false, adult: false, grownUp: true, phone: false, shared: false))
        XCTAssertFalse(MacDevicePage.offersShared(isThis: true, adult: false, grownUp: true, phone: false, shared: false), "never this Mac")
        XCTAssertFalse(MacDevicePage.offersShared(isThis: false, adult: true, grownUp: true, phone: false, shared: false), "never a grown-up's")
        XCTAssertFalse(MacDevicePage.offersShared(isThis: false, adult: false, grownUp: true, phone: true, shared: false), "never a phone")
        XCTAssertTrue(MacDevicePage.offersShared(isThis: false, adult: false, grownUp: true, phone: true, shared: true), "a shared phone can be made someone's")
        XCTAssertEqual(MacDevicePage.familyScreenRow(isThis: true, phone: false, shared: false), .none, "a Mac has no family screen")
        XCTAssertEqual(MacDevicePage.familyScreenRow(isThis: false, phone: true, shared: false), .none)
        XCTAssertEqual(MacDevicePage.familyScreenRow(isThis: false, phone: false, shared: true), .alwaysOn)
        XCTAssertEqual(MacDevicePage.familyScreenRow(isThis: false, phone: false, shared: false), .toggle)
        XCTAssertEqual(MacDevicePage.role(shared: false, adult: false), "A child's own")
        XCTAssertEqual(MacDevicePage.sharedLine(true), "No one's own: it does less than a phone.")
        XCTAssertEqual(MacDevicePage.sharedLine(false), "Someone's own: it asks whose it is.")
        XCTAssertFalse(MacDevicePage.canSaveName("   "), "an empty name is never saved")
    }

    func testAScreenNeverShowsMoreThanItsPhoneShares() {
        XCTAssertTrue(MacDevicePage.allows("everything", sharedAs: "everything"))
        XCTAssertFalse(MacDevicePage.allows("everything", sharedAs: "busy_only"))
        XCTAssertTrue(MacDevicePage.allows("busy_only", sharedAs: "busy_only"))
        XCTAssertFalse(MacDevicePage.allows("busy_only", sharedAs: "off"))
        XCTAssertTrue(MacDevicePage.allows("off", sharedAs: "off"))
        XCTAssertEqual(MacDevicePage.never, ["Private notes and to-dos", "Account numbers, VINs and codes", "Ask and its chats", "Where anyone is right now"])
        XCTAssertEqual(MacDevicePage.withCode(eventsEdit: "code"), ["Take back a star", "Mark a reward given", "Add, change or remove events"])
        XCTAssertEqual(MacDevicePage.anyoneCan(eventsEdit: "anyone").count, 5)
        XCTAssertEqual(MacDevicePage.onlyOnAPhone, ["Removing anything", "Changing chores, rewards and lists", "Calendars, settings and who's in the household"])
        XCTAssertEqual(MacDeviceForm.restChoices.map(MacDeviceForm.minutes),
                       ["1 minute", "2 minutes", "5 minutes", "10 minutes", "15 minutes", "30 minutes", "An hour"])
    }

    func testTheGrownUpsCodeIsTypedTwice() {
        XCTAssertEqual(MacScreenCode.digits("12a345"), "1234")
        XCTAssertEqual(MacScreenCode.step(first: "123", again: nil), .first)
        XCTAssertEqual(MacScreenCode.step(first: "1234", again: nil), .again)
        XCTAssertEqual(MacScreenCode.step(first: "1234", again: "12"), .again)
        XCTAssertEqual(MacScreenCode.step(first: "1234", again: "1243"), .mismatch)
        XCTAssertEqual(MacScreenCode.step(first: "1234", again: "1234"), .done("1234"))
        XCTAssertEqual(MacScreenCode.mismatch, "Those didn't match. Try again.")
    }

    // MARK: Recovery code

    func testWhoMadeTheCodeIsTheCoresAnswer() throws {
        let day = try XCTUnwrap(Day("2026-11-23"))
        let made = RecoveryMaker(device: "d", deviceName: "Sam's iPhone", by: Whom(entity: "sam", name: "Sam"), at: Moment(Date()), on: day)
        XCTAssertEqual(MacRecoveryLines.made(made, zone: .current, note: nil, otherGrownUpPhones: []), "Sam made it on November 23.")
        let unnamed = RecoveryMaker(device: "d", deviceName: "Sam's iPhone", by: nil, at: Moment(Date()), on: day)
        XCTAssertEqual(MacRecoveryLines.made(unnamed, zone: .current, note: nil, otherGrownUpPhones: []), "It was made on Sam's iPhone on November 23.")
        XCTAssertEqual(MacRecoveryLines.made(nil, zone: .current, note: nil, otherGrownUpPhones: []), "It was made before this Mac joined.",
                       "without the core's answer, this Mac's own note")
    }

    // MARK: Reminders, About, For testing

    func testRemindersSayWhetherTheMacWillAsk() {
        XCTAssertEqual(MacRemindersWords.footer(on: true, allowed: nil), "This Mac asks first, the first time a to-do has a day.")
        XCTAssertEqual(MacRemindersWords.footer(on: true, allowed: false), "Notifications are off for Homefellow in System Settings.")
        XCTAssertNil(MacRemindersWords.footer(on: true, allowed: true))
        XCTAssertNil(MacRemindersWords.footer(on: false, allowed: false))
    }

    func testForTestingShowsAfterSevenQuickClicks() {
        var taps: [Date] = []
        let start = Date()
        for i in 0..<6 {
            let r = MacForTesting.tap(at: start.addingTimeInterval(Double(i)), after: taps)
            XCTAssertFalse(r.shows)
            taps = r.taps
        }
        XCTAssertTrue(MacForTesting.tap(at: start.addingTimeInterval(6), after: taps).shows)
        let slow = MacForTesting.tap(at: start.addingTimeInterval(9), after: taps)
        XCTAssertFalse(slow.shows, "a pause starts the count again")
        XCTAssertEqual(slow.taps.count, 1)
    }

    // MARK: A device's kind

    func testThisMacSaysItIsAComputerAndOnlyWhenItsRowDoesnt() {
        XCTAssertEqual(PlatformDevice.coreDeviceType, "computer", "start, join, recover and join_near send this")
        var me = device("m", name: "Sam's Mac", thisDevice: true)
        me.deviceType = "unknown"
        XCTAssertTrue(PlatformDevice.needsToSayType([me]), "a Mac from before devices said their kind says it once")
        me.deviceType = "computer"
        XCTAssertFalse(PlatformDevice.needsToSayType([me]))
        me.deviceType = nil
        XCTAssertFalse(PlatformDevice.needsToSayType([me]), "an older core is left alone")
    }

    func testAPhoneOrAComputerIsNeverOfferedTheFamilyScreenOrShared() {
        XCTAssertTrue(MacDevicePage.noFamilyScreen(deviceType: "phone", name: "Eli's tablet"), "the core's kind wins over the name")
        XCTAssertTrue(MacDevicePage.noFamilyScreen(deviceType: "computer", name: "Jo's iPad"))
        XCTAssertFalse(MacDevicePage.noFamilyScreen(deviceType: "tablet", name: "Jo's iPhone"))
        XCTAssertFalse(MacDevicePage.noFamilyScreen(deviceType: "frame", name: "The hall screen"))
        XCTAssertTrue(MacDevicePage.noFamilyScreen(deviceType: "unknown", name: "Jo's iPhone"), "one that never said: by its name")
        XCTAssertTrue(MacDevicePage.noFamilyScreen(deviceType: nil, name: "Sam's Mac"))
        XCTAssertFalse(MacDevicePage.noFamilyScreen(deviceType: "unknown", name: "Eli's iPad"))
        let computer = MacDevicePage.noFamilyScreen(deviceType: "computer", name: "Sam's Mac")
        XCTAssertEqual(MacDevicePage.familyScreenRow(isThis: false, phone: computer, shared: false), .none)
        XCTAssertFalse(MacDevicePage.offersShared(isThis: false, adult: false, grownUp: true, phone: computer, shared: false))
    }

    // MARK: Backups

    func testABackupFromBeforeTheWordsChangedIsSaidSoAndNotLoaded() {
        func info(current: Bool?, belongs: Bool = true, ours: Bool = true) -> BackupInfo {
            BackupInfo(madeBy: "d", madeAt: Moment(Date()), position: 1, currentKey: current, makerBelongs: belongs, recoverySigned: nil, thisHousehold: ours)
        }
        XCTAssertEqual(MacBackupCheck.refusal(info(current: false)), NearWords.backupEarlierKey)
        XCTAssertNil(MacBackupCheck.refusal(info(current: true)))
        XCTAssertNil(MacBackupCheck.refusal(info(current: nil)), "an older core that doesn't say: loaded, and the core decides")
        XCTAssertEqual(MacBackupCheck.refusal(info(current: true, ours: false)), NearWords.otherHousehold)
        XCTAssertEqual(MacBackupCheck.refusal(info(current: true, belongs: false)), NearWords.makerGone)
    }

    // MARK: Recheck fixes

    func testASharedDevicesSuggestedNamesSaveAsItsName() {
        XCTAssertEqual(MacDevicePage.suggestedNames, ["The kitchen screen", "The hall screen", "The family room screen"])
        XCTAssertEqual(MacDevicePage.nameChange("The hall screen", current: "The kitchen screen")?.name, "The hall screen")
        XCTAssertEqual(MacDevicePage.nameChange("  The hall screen ", current: "x")?.name, "The hall screen", "trimmed")
        XCTAssertNil(MacDevicePage.nameChange("The kitchen screen", current: "The kitchen screen"), "already its name: nothing sent")
        XCTAssertNil(MacDevicePage.nameChange("   ", current: "The kitchen screen"), "never saved empty")
    }

    @MainActor
    func testTheRemovedLineGoesAfterItsTime() async throws {
        XCTAssertEqual(MacPassingLine().seconds, 5, "Removed Jo's iPhone. is said for five seconds")
        let line = MacPassingLine(seconds: 0.05)
        line.show(MacDeviceRows.removed("Jo's iPhone"))
        XCTAssertEqual(line.text, "Removed Jo's iPhone.")
        try await Task.sleep(for: .milliseconds(400))
        XCTAssertNil(line.text, "gone by itself, no Undo")
        line.show("Removed A.")
        line.show("Removed B.")
        XCTAssertEqual(line.text, "Removed B.", "a newer line replaces it")
    }

    func testAPhoneMadeAFamilyScreenIsRefusedInTheIPhonesWords() {
        let notA = CoreRefusal(code: .notA, message: "", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(MacDevicePage.refused(notA), "Only a tablet or a frame can be a family screen.")
        let other = CoreRefusal(code: .childsDevice, message: "", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(MacDevicePage.refused(other), MacWords.failure(other))
    }

    func testWaitingWordsOpenWithLaterAndNewOnesMustBeKept() {
        XCTAssertTrue(MacRecoveryLines.offersLater(.waiting), "words made before and not kept open first, with Later")
        XCTAssertTrue(MacRecoveryLines.offersLater(.writeDown))
        XCTAssertFalse(MacRecoveryLines.offersLater(.madeNow), "words made just now must be kept")
    }
}
