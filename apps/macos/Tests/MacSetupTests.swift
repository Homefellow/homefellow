import AppKit
import Foundation
import XCTest
@testable import Homefellow

// Setup on a Mac asks what the iPhone asks, in the same order and the same words: the iPhone's own SetupDraft,
// SetupWords, CopyWords and RecoveryWords are compiled here (project.yml), and the few rules its screens hold are in
// App/MacSetupShared.swift. These check both, and the Mac's own window rules.

private func person(_ id: String, _ name: String, kind: String?, livesHere: Bool? = true) -> EntitySummary {
    var e = EntitySummary(id: id, name: name, picture: nil, kind: kind, kindLabel: nil)
    e.livesHere = livesHere
    return e
}

private func status(state: DeviceStatus.State = .member, recoveryWaiting: Bool? = nil, hasRecoveryCode: Bool? = nil, copyState: String? = nil) -> DeviceStatus {
    DeviceStatus(state: state, household: "h1", adult: true, device: "d1", person: "p1", unsent: 0, mailbox: nil,
                 recoveryWaiting: recoveryWaiting, hasRecoveryCode: hasRecoveryCode, copyState: copyState)
}

private func device(_ id: String, person: RowID?, thisDevice: Bool = false, removed: Bool = false) -> DeviceInfo {
    DeviceInfo(device: id, thisDevice: thisDevice, name: "Device \(id)", person: person, adult: true, joinedAt: nil,
               removedAt: removed ? 1 : nil, lastEntryAt: nil)
}


/// A core that records every command and answers as a fresh device would: not set up until `start`, then a member;
/// every save succeeds.
private final class RecordingRunner: CoreRunner, @unchecked Sendable {
    let folder: URL? = nil
    private let lock = NSLock()
    private var setUp = false
    private(set) var commands: [[String: Any]] = []

    var names: [String] { lock.withLock { commands.compactMap { $0["do"] as? String } } }
    func all(_ name: String) -> [[String: Any]] { lock.withLock { commands.filter { $0["do"] as? String == name } } }

    func run(_ json: Data) async -> Data {
        let object = (try? JSONSerialization.jsonObject(with: json) as? [String: Any]) ?? [:]
        let name = object["do"] as? String ?? ""
        let reply: [String: Any] = lock.withLock {
            commands.append(object)
            func status() -> [String: Any] {
                ["ok": true, "state": setUp ? "member" : "not_set_up", "household": setUp ? "h1" : NSNull(), "adult": true,
                 "device": "d1", "person": setUp ? "p-sam" : NSNull(), "unsent": 0, "mailbox": NSNull()]
            }
            switch name {
            case "status": return status()
            case "start": setUp = true; return status()
            case "set_household":
                return ["ok": true, "id": "household", "entry": "e\(commands.count)"]
            case "add_entity", "change_entity", "set_household_app", "set_colour":
                return ["ok": true, "id": "row-\(commands.count)", "entry": "e\(commands.count)"]
            default: return ["ok": false, "error": "offline", "message": "not in this test"]
            }
        }
        return (try? JSONSerialization.data(withJSONObject: reply)) ?? Data()
    }
}

final class MacSetupTests: XCTestCase {

    // MARK: The family's page: the iPhone's beats, in order

    func testTheBeatsGoInTheIPhonesOrderWithItsSkips() {
        var d = SetupDraft()
        XCTAssertEqual(d.beat, .household)
        d.nameHousehold("The Riveras")
        XCTAssertEqual(d.beat, .you)
        d.addMe("Sam")
        let sam = d.me!.id
        XCTAssertEqual(d.beat, .picture(sam))
        XCTAssertEqual(d.me?.role, "adult", "the one starting the household is a grown-up")
        d.setPicture(sam, nil)
        XCTAssertEqual(d.beat, .whoElse)
        d.addPerson("Jo")
        let jo = d.cast.last!.id
        XCTAssertEqual(d.beat, .role(jo))
        d.setRole(jo, nil)  // Skip leaves it unsaid
        XCTAssertNil(d.member(jo)?.role)
        XCTAssertEqual(d.beat, .picture(jo))
        d.setPicture(jo, nil)
        d.thatsEveryone()
        XCTAssertEqual(d.beat, .pets)
        d.answerPets(false)
        XCTAssertEqual(d.pets, .none, "No records none")
        XCTAssertEqual(d.beat, .cars)
        d.answerCars(nil)
        XCTAssertEqual(d.cars, .unknown, "Skip leaves it unknown")
        XCTAssertEqual(d.beat, .turned)
    }

    func testACarGetsItsPaintedVehicleAndTheLinesUnderEachSayWhoTheyAre() {
        var d = SetupDraft()
        d.nameHousehold("The Riveras")
        d.addMe("Sam")
        d.addCar("The Honda")
        let car = d.cast.last!.id
        d.setCarKind(car, "car")
        XCTAssertEqual(d.member(car)?.picture, .face("thing-vehicle-car"))
        XCTAssertEqual(d.line(for: d.member(car)!), "The car.")
        XCTAssertEqual(d.line(for: d.me!), "That's you.")
    }

    func testTheQuestionsButtonsAndExamplesAreTheIPhones() {
        var d = SetupDraft()
        XCTAssertEqual(MeetFamilyRules.question(.household, in: d), "What do you call your household?")
        XCTAssertEqual(MeetFamilyRules.field(.household, in: d)?.placeholder, "Household name")
        XCTAssertEqual(MeetFamilyRules.field(.household, in: d)?.example, "For example, the Riveras")
        XCTAssertEqual(MeetFamilyRules.field(.you, in: d)?.example, "For example, Sam")
        d.nameHousehold("The Riveras")
        d.addMe("Sam")
        d.addPerson("Jo")
        XCTAssertEqual(MeetFamilyRules.question(d.beat, in: d), "Jo is")
        XCTAssertEqual(MeetFamilyRules.question(.picture(d.me!.id), in: d), "A picture for you")
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .household, typed: "", people: 0)?.enabled, false)
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .you, typed: "Sam", people: 0)?.title, "Add me")
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .whoElse, typed: "", people: 1)?.title, "It's just me")
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .whoElse, typed: "", people: 2)?.title, "That's everyone")
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .whoElse, typed: "Jo", people: 2)?.title, "Add Jo")
        XCTAssertEqual(MeetFamilyRules.nameButton(beat: .carName, typed: "", people: 2)?.title, "Add it")
        XCTAssertEqual(MeetFamilyRules.nearTheEnd(.pets), "Two quick ones, then your week.")
        XCTAssertEqual(MeetFamilyRules.nearTheEnd(.cars), "Last one, then your week.")
        XCTAssertEqual(MeetFamilyRules.nextCircleLabel(beat: .you, meAdded: false, everyoneSaid: false, typed: ""), "You")
        XCTAssertEqual(MeetFamilyRules.nextCircleLabel(beat: .whoElse, meAdded: true, everyoneSaid: false, typed: ""), "Who else?")
        XCTAssertEqual(MeetFamilyRules.petKinds.map(\.0), ["Dog", "Cat", "Bird", "Fish", "Rabbit", "Something else"])
        XCTAssertEqual(MeetFamilyRules.carKinds.map(\.0), ["Car", "Motorcycle", "Bicycle", "Something else"])
        // Never one face alone on a row: four across for four, three for five or six.
        XCTAssertEqual(MeetFamilyRules.castStyle(circles: 3).columns, 3)
        XCTAssertEqual(MeetFamilyRules.castStyle(circles: 4).columns, 4)
        XCTAssertEqual(MeetFamilyRules.castStyle(circles: 4).size, 84)
        XCTAssertEqual(MeetFamilyRules.castStyle(circles: 5).columns, 3)
        XCTAssertEqual(MeetFamilyRules.castStyle(circles: 5).size, 64)
        XCTAssertEqual(MeetFamilyRules.castStyle(circles: 7).columns, 4)
    }

    func testEveryoneAddedGoesInAsTheCoreTakesThem() {
        let grownUp = CastMember(id: "a", kind: .person, name: "Jo", role: "adult")
        guard case .person(let p) = SetupApply.fields(grownUp) else { return XCTFail() }
        XCTAssertEqual(p.role, .set("adult"))
        XCTAssertEqual(p.livesHere, .set(true))
        let unsaid = CastMember(id: "b", kind: .person, name: "Kit")
        guard case .person(let q) = SetupApply.fields(unsaid) else { return XCTFail() }
        XCTAssertEqual(q.role, .keep, "a skipped answer says nothing")
    }

    func testStartingWithoutAConnectionSaysSoAsAWait() {
        let offline = CoreRefusal(code: .offline, message: "", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(SetupApply.startFailure(offline), "Starting needs a connection. Try again when you're online.")
        let noMailbox = CoreRefusal(code: .noMailbox, message: "", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(SetupApply.startFailure(noMailbox), SetupApply.needsConnection)
        XCTAssertTrue(MacSetupLine.isWait(SetupApply.needsConnection))
        XCTAssertFalse(MacSetupLine.isWait("This invite has been used or has run out. Ask for a new one."))
    }

    func testAStartTheMailboxHeldBackSaysHowLongNotThatItNeedsAConnection() throws {
        let now = try XCTUnwrap(CoreRefusal.mailboxTime("2026-12-03T10:00:00Z"))
        // The core's refusal as it comes: the mailbox's per-network limit on starts (`too_many_tries`).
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
        XCTAssertFalse(MacSetupLine.isWait(SetupApply.startFailure(waiting(nil), now: now)), "said as the iPhone's failed line")
        // No connection is still said as such.
        for code in [RefusalCode.offline, .noAnswer, .noMailbox, .badAddress] {
            XCTAssertEqual(SetupApply.startFailure(CoreRefusal(code: code, message: "", mailboxSaid: nil, looksLike: nil), now: now), SetupApply.needsConnection)
        }
        // The mailbox's own refusals as for saving.
        XCTAssertEqual(SetupApply.startFailure(CoreRefusal(code: .refused, message: "", mailboxSaid: "upgrade_required", looksLike: nil), now: now),
                       "Update Homefellow to keep your home up to date.")
        XCTAssertEqual(SetupApply.startFailure(CoreRefusal(code: .refused, message: "", mailboxSaid: "full", looksLike: nil), now: now),
                       "That didn't work. Try again.")
    }

    // MARK: The week

    func testTheWeeksStepsEndAfterTheInviteAndAJoinerIsAskedLess() {
        XCTAssertEqual(SetupWeekSteps.step(after: .connect, joining: false), .calendars)
        XCTAssertEqual(SetupWeekSteps.step(after: .calendars, joining: false), .invite)
        XCTAssertEqual(SetupWeekSteps.step(after: .invite, joining: false), .ending)
        XCTAssertEqual(SetupWeekSteps.step(after: .calendars, joining: true), .ending, "a joiner is never shown the invites")
        // A Mac closed on a step that's gone (the week in full, the household apps) opens on the one in its place.
        XCTAssertEqual(SetupWeekSteps.named("week:week"), .calendars)
        XCTAssertEqual(SetupWeekSteps.named("week:apps"), .invite)
        XCTAssertEqual(SetupWeekSteps.named("join:calendars"), .calendars)
        XCTAssertNil(SetupWeekSteps.named("join:which"))
        for step in [SetupWeekSteps.Step.connect, .calendars, .invite] {
            XCTAssertEqual(SetupWeekSteps.named("week:\(SetupWeekSteps.name(step))"), step)
        }
    }

    // MARK: Lights on: the family's page in rows

    func testTheRowSomeoneIsAddedToSaysWhoTheyAre() {
        var d = SetupDraft()
        d.household = "The Riveras"
        // A child typed before any grown-up: nobody is this Mac's person yet, and the page can't go on.
        let eli = d.add("Eli", to: .children)!
        XCTAssertNil(d.you)
        XCTAssertFalse(d.canStart)
        XCTAssertEqual(d.startHint, "Add yourself to carry on.")
        let sam = d.add("  Sam ", to: .grownUps)!
        let jo = d.add("Jo", to: .grownUps)!
        let biscuit = d.add("Biscuit", to: .pets)!
        XCTAssertNil(d.add("   ", to: .grownUps), "a blank name adds nobody")
        XCTAssertEqual(d.you?.id, sam.id)
        XCTAssertEqual(d.me?.id, sam.id, "this Mac's person stands first, whoever was typed first")
        XCTAssertEqual(d.members(in: .grownUps).map(\.name), ["Sam", "Jo"])
        XCTAssertEqual(d.members(in: .children).map(\.name), ["Eli"])
        XCTAssertEqual(d.members(in: .pets).map(\.name), ["Biscuit"])
        XCTAssertEqual([sam, jo, eli].map { d.member($0.id)?.role }, ["adult", "adult", "child"])
        XCTAssertEqual(d.member(biscuit.id)?.kind, .pet)
        XCTAssertNil(d.member(biscuit.id)?.kindWord, "what a pet is stays unsaid until its card says")
        XCTAssertTrue(d.canStart)
        XCTAssertEqual(d.startButton, "That's everyone")
        // As the core takes them: the row's role, and nothing for a pet's kind.
        guard case .person(let child) = SetupApply.fields(d.member(eli.id)!) else { return XCTFail() }
        XCTAssertEqual(child.role, .set("child"))
        guard case .animal(let pet) = SetupApply.fields(d.member(biscuit.id)!) else { return XCTFail() }
        XCTAssertEqual(pet.kind, .keep)

        // Moving between the two rows changes who they are; this Mac's person and a pet stay where they are.
        d.move(jo.id, to: .children)
        XCTAssertEqual(d.member(jo.id)?.role, "child")
        d.move(jo.id, to: .grownUps)
        XCTAssertEqual(d.row(of: d.member(jo.id)!), .grownUps)
        d.move(sam.id, to: .children)
        XCTAssertEqual(d.member(sam.id)?.role, "adult")
        d.move(biscuit.id, to: .children)
        XCTAssertEqual(d.member(biscuit.id)?.kind, .pet)

        var alone = SetupDraft()
        alone.household = "Sam's"
        alone.add("Sam", to: .grownUps)
        XCTAssertEqual(alone.startButton, "It's just me")
        XCTAssertNil(alone.startHint, "nothing is said beside the button once the page can go on")
        XCTAssertEqual(SetupDraft().startHint, "Give your household a name to carry on.")
        XCTAssertEqual(FamilyRow.grownUps.adder(youAdded: false), "You")
        XCTAssertEqual(FamilyRow.grownUps.adder(youAdded: true), "Add a grown-up")
        XCTAssertEqual(FamilyRow.grownUps.prompt(youAdded: false), "Your name")
    }

    func testEveryoneGetsTheNextColourNobodyHasFromAllTen() {
        XCTAssertEqual(PersonColours.all.count, 10)
        var d = SetupDraft()
        for n in 0..<10 { d.add("P\(n)", to: n == 0 ? .grownUps : .children) }
        XCTAssertEqual(Set(d.cast.compactMap(\.colour)).count, 10, "ten on the page, ten colours")
        XCTAssertEqual(d.cast.first?.colour, "teal")
        let eleventh = d.add("P10", to: .pets)!
        XCTAssertTrue(PersonColours.all.contains(eleventh.colour ?? ""), "past ten, the colours go round again")
        // A colour given back is the next one handed out.
        d.remove(d.cast[3].id)
        XCTAssertEqual(PersonColours.next(taken: d.cast.dropLast().map(\.colour)), "blue")
    }

    func testNoPetsIsAnAnswerAndAnEmptyRowStaysUnsaid() {
        var d = SetupDraft()
        d.household = "The Riveras"
        d.add("Sam", to: .grownUps)
        XCTAssertEqual(d.pets, .unknown, "a Pets row left alone says nothing")
        XCTAssertEqual(d.cars, .unknown, "cars are never asked in setup")
        d.sayNoPets()
        XCTAssertEqual(d.pets, ListAnswer.none)
        d.unsayNoPets()
        XCTAssertEqual(d.pets, .unknown, "Change takes the answer back")
        d.sayNoPets()
        let biscuit = d.add("Biscuit", to: .pets)!
        XCTAssertEqual(d.pets, .unknown, "a pet on the page takes No pets back, and never says that's all of them")
        d.sayNoPets()
        XCTAssertEqual(d.pets, .unknown, "No pets can't be said with a pet on the page")
        d.remove(biscuit.id)
        XCTAssertEqual(d.pets, .unknown)
    }

    @MainActor
    func testTheHouseholdIsToldOnlyWhatThePageSaid() async throws {
        func lists(_ d: SetupDraft) async throws -> (lists: [String: Any], names: [String], runner: RecordingRunner) {
            let runner = RecordingRunner()
            let store = HomeStore(runner: runner, preview: true)
            _ = try await SetupApply.run(d, store: store, mailbox: "https://mailbox.example.org") { _ in }
            store.finishSetup()
            let change = try XCTUnwrap(runner.all("set_household").last?["change"] as? [String: Any])
            return (change, runner.names, runner)
        }
        var d = SetupDraft()
        d.household = "The Riveras"
        d.add("Sam", to: .grownUps)
        d.add("Eli", to: .children)
        d.beat = .turned
        var said = try await lists(d)
        XCTAssertEqual(said.lists["people_list"] as? String, "complete")
        XCTAssertNil(said.lists["animals_list"], "nothing said about pets: unknown, so Home may ask")
        XCTAssertNil(said.lists["vehicles_list"], "cars are left to Home")
        XCTAssertTrue(d.hasChildren)
        XCTAssertEqual(said.runner.all("start").first?["setup_children"] as? Bool, true)
        XCTAssertTrue(said.runner.all("set_household_app").isEmpty)
        let eli = try XCTUnwrap(said.runner.all("add_entity").first?["entity"] as? [String: Any])
        XCTAssertEqual(eli["name"] as? String, "Eli")

        d.sayNoPets()
        said = try await lists(d)
        XCTAssertEqual(said.lists["animals_list"] as? String, "none", "No pets is recorded as none")

        var grownUpsOnly = SetupDraft()
        grownUpsOnly.household = "The Lees"
        grownUpsOnly.add("Min", to: .grownUps)
        grownUpsOnly.add("Biscuit", to: .pets)
        said = try await lists(grownUpsOnly)
        XCTAssertNil(said.lists["animals_list"], "a pet on the page doesn't say it's the only one")
        XCTAssertFalse(grownUpsOnly.hasChildren)
        XCTAssertEqual(said.runner.all("start").first?["setup_children"] as? Bool, false)
        XCTAssertTrue(said.runner.all("set_household_app").isEmpty)
    }

    @MainActor
    func testBackFromTheFamilysPageKeepsEverythingSaid() {
        var d = SetupDraft()
        d.household = "The Riveras"
        let sam = d.add("Sam", to: .grownUps)!
        d.add("Jo", to: .grownUps)
        d.add("Eli", to: .children)
        d.update(sam.id) { $0.picture = .face("person-04"); $0.colour = "plum" }
        d.sayNoPets()
        let model = MacSetupModel(stage: .meet, draft: d)
        model.backToStart()
        XCTAssertEqual(model.stage, .start)
        XCTAssertEqual(model.draft, d, "Back turns to the first screen and keeps the page as it was")
        XCTAssertEqual(model.draft.household, "The Riveras", "the first screen's field shows the name again")
        model.stage = .meet
        XCTAssertEqual(model.draft.members(in: .grownUps).map(\.name), ["Sam", "Jo"])
        XCTAssertEqual(model.draft.member(sam.id)?.picture, .face("person-04"))
        XCTAssertEqual(model.draft.member(sam.id)?.colour, "plum")
        XCTAssertEqual(model.draft.pets, ListAnswer.none)
        // Only giving the household up starts over.
        model.startOver()
        XCTAssertEqual(model.draft, SetupDraft())
    }

    func testTheHouseLightsAWindowForEachOneUpToItsThree() {
        XCTAssertEqual((0...6).map(HouseLights.lit), [0, 1, 2, 3, 3, 3, 3], "the porch lantern alone, then a window each, never a count past three")
        XCTAssertEqual(MacSetupPainting.lights.count, HouseLights.windows + 1, "the lantern and three windows")
        XCTAssertEqual(MacSetupPainting.lights.map(\.pane), [MacSetupPainting.lit[3], MacSetupPainting.lit[2], MacSetupPainting.lit[1], MacSetupPainting.lit[0]],
                       "the lantern, the door, the front window, the attic")
        // The first screen gives the house the larger part of the window, within bounds.
        XCTAssertEqual(MacSetupStart.paintingWidth(window: 1240), 694)
        XCTAssertEqual(MacSetupStart.paintingWidth(window: 600), 360)
        XCTAssertEqual(MacSetupStart.paintingWidth(window: 2000), 900)
        // At the window's least the block beside it has exactly its own width and margins.
        let least = MacWindowBounds.least.width
        XCTAssertEqual(least - MacSetupStart.paintingWidth(window: least), MacSetupStart.block + 2 * MacSpace.xxl)
    }

    // MARK: Lights on: a calendar's faces

    func testAClickOnAFaceSwitchesACalendarOnAndSaysWhoseItIs() {
        let jo = CalendarFace.person("jo"), eli = CalendarFace.person("eli")
        // Off: one click switches it on as that face's.
        var now = CalendarFaces.click(jo, on: false, chosen: nil)
        XCTAssertTrue(now.on)
        XCTAssertEqual(now.chosen, jo)
        XCTAssertEqual(now.chosen?.whose, "jo")
        // Another face hands it over; it stays on.
        now = CalendarFaces.click(eli, on: true, chosen: jo)
        XCTAssertTrue(now.on)
        XCTAssertEqual(now.chosen, eli)
        // The house: everyone's, nobody's own in the household's record.
        now = CalendarFaces.click(.family, on: true, chosen: eli)
        XCTAssertEqual(now.chosen, .family)
        XCTAssertNil(now.chosen?.whose)
        XCTAssertEqual(CalendarFace(whose: nil), .family)
        XCTAssertEqual(CalendarFace(whose: "jo"), jo)
        // The chosen face again switches it off.
        now = CalendarFaces.click(.family, on: true, chosen: .family)
        XCTAssertFalse(now.on)
        XCTAssertNil(now.chosen)
        XCTAssertEqual(CalendarFaces.words(on: false, chosen: nil) { _ in nil }, "Off")
        XCTAssertEqual(CalendarFaces.words(on: true, chosen: .family) { _ in nil }, "Everyone's")
        XCTAssertEqual(CalendarFaces.words(on: true, chosen: jo) { _ in "Jo" }, "Jo's")
        XCTAssertEqual(CalendarFaces.words(on: true, chosen: .person("s")) { _ in "Chris" }, "Chris'")
    }

    func testACalendarsNameOnlyPointsToAFaceAndAJoinersPointToTheJoiner() {
        let people: [(id: RowID, name: String)] = [("sam", "Sam"), ("jo", "Jo"), ("eli", "Eli"), ("nora", "Nora")]
        func hint(_ name: String, account: String? = "iCloud", me: RowID? = "sam") -> CalendarFace? {
            CalendarFaces.suggested(name: name, account: account, people: people, me: me)
        }
        XCTAssertEqual(hint("Eli school"), .person("eli"), "someone's name in the calendar's name")
        XCTAssertEqual(hint("NORA's swimming"), .person("nora"))
        XCTAssertEqual(hint("Family"), .family)
        XCTAssertEqual(hint("US Holidays", account: "Subscribed Calendars"), .family)
        XCTAssertEqual(hint("Term dates", account: "Subscribed Calendars"), .family, "one the Mac only subscribes to is everyone's")
        XCTAssertEqual(hint("Work"), .person("sam"), "otherwise this Mac's own person")
        XCTAssertEqual(hint("Eli and Nora"), .person("sam"), "two names point to nobody in particular")
        XCTAssertEqual(hint("Joanna"), .person("sam"), "part of a word isn't a name")
        // On a Mac that joined, the calendars are the joiner's, never the family's by default.
        XCTAssertEqual(hint("Home", me: "jo"), .person("jo"))
        XCTAssertEqual(hint("Calendar", me: "jo"), .person("jo"))
        XCTAssertEqual(hint("Family", me: "jo"), .family)
        XCTAssertNil(hint("Work", me: nil), "before the Mac says whose it is, there's nobody to point to")
        // Only a hint: a calendar the name points to is still off, and whose it is unsaid, until a click.
        let untouched = CalendarFaces.words(on: false, chosen: nil) { _ in "Sam" }
        XCTAssertEqual(untouched, "Off")
    }

    func testNewEventsGoToFamilyWhenItsOnAndOtherwiseStayInHomefellow() {
        func cal(_ id: String, _ name: String) -> CalendarInfo {
            CalendarInfo(id: id, name: name, colour: nil, whose: nil, account: nil, sentBy: nil, sentHere: true, senderRemoved: false,
                         shownAs: nil, readFrom: nil, readTo: nil, readAt: nil, key: id)
        }
        XCTAssertEqual(NewEventsDefault.pick([cal("w", "Work"), cal("f", "family")])?.id, "f")
        XCTAssertNil(NewEventsDefault.pick([cal("w", "Work"), cal("h", "Home")]), "nobody's calendar is chosen for them")
        XCTAssertEqual(NewEventsDefault.line("Family"), "New events go to Family.")
        XCTAssertEqual(NewEventsDefault.line(nil), "New events you add here stay in Homefellow.")
        XCTAssertEqual(ConnectWords.connect, "Connect calendars on this Mac")
    }

    // MARK: Lights on: the first-day card

    func testTheFirstDayCardShowsForAWeekOnAGrownUpsOwnMacAndCanBePutAway() {
        let day = Day(year: 2026, month: 12, day: 11)!
        func shows(started: Day? = day, today: Day = day, dismissed: Bool = false, role: String? = "grown_up", familyScreen: Bool = false,
                   cannotChange: Bool = false, actions: Int = 2) -> Bool {
            FirstDay.shows(started: started, today: today, dismissed: dismissed, role: role, familyScreen: familyScreen,
                           cannotChange: cannotChange, actions: actions)
        }
        XCTAssertTrue(shows())
        XCTAssertTrue(shows(today: day.adding(days: 6)), "through its week")
        XCTAssertFalse(shows(today: day.adding(days: 7)), "gone by itself after seven days")
        XCTAssertFalse(shows(today: day.adding(days: -1)))
        XCTAssertFalse(shows(started: nil), "never on a Mac that didn't set up or join")
        XCTAssertFalse(shows(dismissed: true), "Not now puts it away for good")
        XCTAssertFalse(shows(familyScreen: true), "never on a family screen")
        XCTAssertFalse(shows(role: "shared"), "never on a shared device")
        XCTAssertFalse(shows(role: "child"), "never on a child's")
        XCTAssertFalse(shows(cannotChange: true))
        XCTAssertTrue(shows(actions: 0), "on the first day it greets even with nothing left to do")
        XCTAssertFalse(shows(today: day.adding(days: 1), actions: 0), "after that, only while something's left")
        XCTAssertEqual(FirstDay.greeting("The Riveras"), "Welcome home, Riveras.")
        XCTAssertEqual(FirstDay.greeting("Sam's"), "Welcome home, Sam's.")
        XCTAssertEqual(FirstDay.greeting(nil), "Welcome home.")
    }

    func testTheFirstDayCardOffersOnlyPeopleAndDevicesAndNeverMoreThanTwo() {
        // A household just set up on this Mac alone, with Jo still to come and no calendars: the first two.
        XCTAssertEqual(FirstDay.actions(inviting: ["Jo"], onlyThisDevice: true, canConnect: true), [.invite(name: "Jo"), .addPhone])
        XCTAssertEqual(FirstDay.most, 2)
        // Jo has joined: this Mac isn't the only device, so its own phone isn't pressed either.
        XCTAssertEqual(FirstDay.actions(inviting: [], onlyThisDevice: false, canConnect: true), [.calendars])
        XCTAssertEqual(FirstDay.actions(inviting: [], onlyThisDevice: true, canConnect: false), [.addPhone])
        XCTAssertEqual(FirstDay.actions(inviting: [], onlyThisDevice: false, canConnect: false), [], "nothing is made up")
        // Several grown-ups still to come are the family, never a list of names.
        XCTAssertEqual(FirstDay.actions(inviting: ["Jo", "Gran"], onlyThisDevice: false, canConnect: false), [.invite(name: nil)])
        XCTAssertEqual(FirstDay.Action.invite(name: "Jo").words, "Invite Jo")
        XCTAssertEqual(FirstDay.Action.invite(name: nil).words, "Invite family")
        XCTAssertEqual(FirstDay.Action.addPhone.words, "Add your phone")
        XCTAssertEqual(FirstDay.Action.calendars.words, "Connect calendars")
    }

    // MARK: Lights on: polish

    func testEveryRowAddsTheSameWayAndNothingOpensByItself() {
        var d = SetupDraft()
        d.household = "The Riveras"
        var adder = FamilyAdder()
        XCTAssertNil(adder.submit(into: &d), "Return with no field open does nothing")
        // A grown-up, a child and a pet alike: Return adds them, the field stays for the next, and that is all.
        for (row, name) in [(FamilyRow.grownUps, "Sam"), (.children, "Eli"), (.pets, "Biscuit")] {
            adder.open(row)
            adder.typed = " \(name) "
            let added = adder.submit(into: &d)
            XCTAssertEqual(added?.name, name)
            XCTAssertEqual(d.row(of: added!), row)
            XCTAssertEqual(adder, FamilyAdder(row: row, typed: ""), "the same field, empty, ready for the next one")
        }
        // Several in a row, with no stop between them: a pet is typed like anyone.
        adder.open(.pets)
        for name in ["Mango", "Pip"] {
            adder.typed = name
            adder.submit(into: &d)
        }
        XCTAssertEqual(d.members(in: .pets).map(\.name), ["Biscuit", "Mango", "Pip"])
        XCTAssertEqual(adder.row, .pets)
        // A pet arrives with no picture and no kind said: its face is clicked for those.
        XCTAssertTrue(d.members(in: .pets).allSatisfy { $0.picture == .letter && $0.kindWord == nil })
        // Return with nothing typed puts the field away, as Escape does.
        adder.typed = "   "
        XCTAssertNil(adder.submit(into: &d))
        XCTAssertEqual(adder, FamilyAdder())
        adder.open(.children)
        adder.typed = "half"
        adder.close()
        XCTAssertEqual(adder, FamilyAdder())
    }

    func testAPetWithNoPictureIsAPawAndAPersonTheirLetter() {
        XCTAssertTrue(MacAvatarLook.showsPaw(animal: true, picture: nil))
        XCTAssertFalse(MacAvatarLook.showsPaw(animal: true, picture: "animal-01"), "its own picture, once it has one")
        XCTAssertFalse(MacAvatarLook.showsPaw(animal: false, picture: nil), "a person keeps their letter")
    }

    func testTheFamilyKeepsTheOrderItWasAddedIn() {
        // The household lists its people by name; setup's page had Sam, then Jo, then Nora before Eli.
        let byName = [person("eli", "Eli", kind: "child"), person("jo", "Jo", kind: "adult"), person("nora", "Nora", kind: "child"),
                      person("sam", "Sam", kind: "adult")]
        let recorded = ["sam", "jo", "nora", "eli", "biscuit"]
        XCTAssertEqual(FamilyOrder.sorted(byName, recorded: recorded, me: "sam").map(\.name), ["Sam", "Jo", "Nora", "Eli"])
        // This Mac's person first, then the other grown-ups, then the children, whatever order they were typed in.
        XCTAssertEqual(FamilyOrder.sorted(byName, recorded: ["eli", "nora", "jo", "sam"], me: "sam").map(\.name), ["Sam", "Jo", "Eli", "Nora"])
        // Someone added after setup comes after those it knew, in their own group.
        let later = byName + [person("gran", "Gran", kind: "adult"), person("ada", "Ada", kind: "child")]
        XCTAssertEqual(FamilyOrder.sorted(later, recorded: recorded, me: "sam").map(\.name), ["Sam", "Jo", "Gran", "Nora", "Eli", "Ada"])
        // A Mac that joined has nothing recorded: its own person first, the rest as the household has them.
        XCTAssertEqual(FamilyOrder.sorted(byName, recorded: [], me: "jo").map(\.name), ["Jo", "Sam", "Eli", "Nora"])
        // What's recorded is the household's ids for the page's own order.
        var d = SetupDraft()
        let sam = d.add("Sam", to: .grownUps)!, eli = d.add("Eli", to: .children)!, jo = d.add("Jo", to: .grownUps)!
        d.applied = [sam.id: "p-sam", eli.id: "p-eli", jo.id: "p-jo"]
        XCTAssertEqual(FamilyOrder.order(of: d), ["p-sam", "p-eli", "p-jo"])
        FamilyOrder.forget()
        XCTAssertEqual(FamilyOrder.recorded, [])
        FamilyOrder.recorded = ["p-sam", "p-jo"]
        XCTAssertEqual(FamilyOrder.recorded, ["p-sam", "p-jo"])
        FamilyOrder.forget()
    }

    func testAnInvitesCodeIsNamedForWhosePhoneScansIt() {
        XCTAssertEqual(InviteCodeWords.title(name: "Jo"), "Scan with Jo's phone")
        XCTAssertEqual(InviteCodeWords.title(name: "Chris"), "Scan with Chris' phone")
        XCTAssertEqual(InviteCodeWords.title(name: nil), "Scan with a phone")
        XCTAssertEqual(InviteCodeWords.line(name: "Jo", household: "The Riveras"),
                       "Open the camera on Jo's phone and point it at this code to join the Riveras.")
        XCTAssertEqual(InviteCodeWords.line(name: nil, household: nil), "Open the camera on the phone and point it at this code to join your household.")
        XCTAssertEqual(InviteCodeWords.yoursTitle, "Scan with your phone")
        XCTAssertEqual(InviteCodeWords.yoursLine(household: "The Riveras"), "Open the camera on your phone and point it at this code to join the Riveras.")
        // The invites' page: one heading, one sentence, and a row's one line beside its two buttons.
        XCTAssertEqual(InvitePageWords.heading, "Bring everyone in")
        XCTAssertEqual(InvitePageWords.line, "Each grown-up gets their own way in.")
        XCTAssertEqual(InvitePageWords.row(name: "Jo", joined: nil, went: nil), "The invite works once, for a day.")
        XCTAssertEqual(InvitePageWords.row(name: "Jo", joined: nil, went: .copied), "Copied. Paste it where Jo will see it.")
        XCTAssertEqual(InvitePageWords.row(name: nil, joined: nil, went: .copied), "Copied. Open it on your phone.")
        XCTAssertEqual(InvitePageWords.row(name: "Jo", joined: nil, went: .sent), "Sent. It works once, for a day.")
        XCTAssertEqual(InvitePageWords.row(name: "Jo", joined: "Jo's iPhone", went: .sent), "Jo's iPhone joined.")
    }

    func testEveryGrownUpHasACardOfOneSizeAndThisMacsPersonsIsForTheirOwnPhone() {
        // Another grown-up's card is an invite by name.
        XCTAssertEqual(InvitePageWords.title(name: "Jo", joined: false), "Invite Jo")
        XCTAssertEqual(InvitePageWords.title(name: "Jo", joined: true), "Jo is in")
        XCTAssertNil(InvitePageWords.status(mine: false, joined: false), "nothing at its corner until there's something to say")
        XCTAssertEqual(InvitePageWords.status(mine: false, joined: true), "Joined")
        // This Mac's own person's is for their own phone, in the first-day card's words; they're in on this Mac already.
        XCTAssertEqual(InvitePageWords.title(name: nil, joined: false), "Add your phone")
        XCTAssertEqual(InvitePageWords.title(name: nil, joined: false), FirstDay.Action.addPhone.words)
        XCTAssertEqual(InvitePageWords.title(name: nil, joined: true), "Your phone is in")
        XCTAssertEqual(InvitePageWords.row(name: nil, joined: nil, went: nil), "Take your home with you.")
        XCTAssertEqual(InvitePageWords.row(name: nil, joined: "Sam's iPhone", went: nil), "Sam's iPhone joined.")
        XCTAssertEqual(InvitePageWords.status(mine: true, joined: false), "This Mac")
        XCTAssertEqual(InvitePageWords.status(mine: true, joined: true), "This Mac", "still on this Mac once their phone is in too")
        // Two cards share the page's measure, each half of it; more stand two across; one on its own lies across it.
        let measure = MacSetupLayout.measure, gap = MacInviteLineUp.gap
        XCTAssertEqual(measure, 560)
        XCTAssertEqual(MacInviteLineUp.across(cards: 2, width: measure), 2)
        XCTAssertEqual(MacInviteLineUp.card(cards: 2, width: measure), 274)
        XCTAssertEqual(2 * MacInviteLineUp.card(cards: 2, width: measure) + gap, measure, "edge to edge, as the week's card is")
        XCTAssertEqual(MacInviteLineUp.across(cards: 3, width: measure), 2, "three and four stand two across")
        XCTAssertEqual(MacInviteLineUp.across(cards: 1, width: measure), 1)
        XCTAssertEqual(MacInviteLineUp.card(cards: 1, width: measure), measure, "someone on their own: one card across the same measure")
        XCTAssertTrue(MacInviteLineUp.lies(cards: 1, width: measure), "lying, its face beside its words")
        XCTAssertFalse(MacInviteLineUp.lies(cards: 2, width: measure))
        XCTAssertFalse(MacInviteLineUp.lies(cards: 1, width: 296), "a narrow page's one card stands")
        XCTAssertEqual(MacInviteLineUp.card(cards: 1, width: 296), 296)
        // The narrowest window: one to a row, as wide as the page.
        XCTAssertEqual(MacInviteLineUp.across(cards: 2, width: 296), 1)
        XCTAssertEqual(MacInviteLineUp.card(cards: 2, width: 296), 296)
        XCTAssertGreaterThan(MacInviteLineUp.face, MacMeetFamilyView.portrait, "larger than the family's page drew them")
    }

    func testEverySetupPageSaysItsOwnNameInOneSpot() {
        // The room over a page's head is the same on every page: none in the window at its least height, three
        // tenths of what a taller one gains, to a most.
        XCTAssertEqual(MacSetupLayout.headDrop(height: MacWindowBounds.least.height), 0)
        XCTAssertEqual(MacSetupLayout.headDrop(height: 600), 0)
        XCTAssertEqual(MacSetupLayout.headDrop(height: MacWindowBounds.opens.height), 48)
        XCTAssertEqual(MacSetupLayout.headDrop(height: 920), 84)
        XCTAssertEqual(MacSetupLayout.headDrop(height: 2000), 120)
        // The painting's column is a third of the window, within bounds, so the page beside it is never the
        // smaller part and its one measure stands in the page's middle with the same room on both sides.
        XCTAssertEqual(MacSetupLayout.painting(window: 900), 306)
        XCTAssertEqual(MacSetupLayout.painting(window: 1240), 422)
        XCTAssertEqual(MacSetupLayout.painting(window: 1520), 517)
        XCTAssertEqual(MacSetupLayout.painting(window: 2400), 520)
        XCTAssertEqual(MacSetupLayout.painting(window: 600), 300)
        for window in [CGFloat(900), 1240, 1520, 1920] {
            XCTAssertGreaterThan(window - MacSetupLayout.painting(window: window), MacSetupLayout.painting(window: window), "the page keeps the larger part")
        }
        // At the window's least the page's column is all but its whole measure; two invites still stand side by side.
        let column = 900 - MacSetupLayout.painting(window: 900) - 2 * MacSpace.xl
        XCTAssertEqual(column, 530)
        XCTAssertEqual(MacInviteLineUp.across(cards: 2, width: column), 2)
        XCTAssertEqual(MacSetupHeadline.size, 30)
        // Joining's pages, each its screen's one heading (nothing is written on the painting).
        XCTAssertEqual(JoinWords.heading, "Join your family")
        XCTAssertEqual(JoinWords.which, "Which one are you?")
        XCTAssertEqual(JoinWords.alreadyHere, "Your family's already here.")
        XCTAssertEqual(JoinWords.hi("Jo"), "Hi, Jo.")
        XCTAssertEqual(JoinWords.hi(" "), "Hi.")
        XCTAssertEqual(JoinWords.picture, "A picture for you")
        XCTAssertEqual(JoinWords.andYou, "And you?")
        // The household's faces on them: six to a row across the same measure, the first on the page's edge.
        XCTAssertEqual(MacSetupFaceLayout.cell, 88)
        XCTAssertLessThanOrEqual(6 * MacSetupFaceLayout.cell, 530, "six across in the page's column at the window's least")
        XCTAssertLessThanOrEqual(6 * MacSetupFaceLayout.cell, MacSetupLayout.measure)
        XCTAssertGreaterThan(MacSetupFaceLayout.cell, MacMeetFamilyView.portrait)
        XCTAssertEqual(MacSetupFaceLayout.overhang, 6)
        // The calendars: the week's name where the connect page's heading stood, and what a click on a face does.
        XCTAssertEqual(ConnectWords.week(of: "The Riveras"), "The Riveras' week")
        XCTAssertEqual(ConnectWords.chooseLine, "Click a face to bring a calendar in. Click it again to leave it out.")
        // The recovery code: three columns of eight, the whole code in view.
        XCTAssertEqual(MacRecoverView.columns * MacRecoverView.rows, 24)
        XCTAssertEqual(MacRecoverView.columns, 3)
    }

    func testTheExampleWeekIsTheFamilysOwnNamesAColumnAPersonAndOneForEveryone() throws {
        // Friday, December 11, 2026: the next seven days run to Thursday the 17th.
        let today = try XCTUnwrap(Day(year: 2026, month: 12, day: 11))
        let sam = ExampleWeek.Someone(id: "s", name: "Sam", child: false), jo = ExampleWeek.Someone(id: "j", name: "Jo", child: false)
        let eli = ExampleWeek.Someone(id: "e", name: "Eli", child: true), nora = ExampleWeek.Someone(id: "n", name: "Nora", child: true)
        let week = ExampleWeek.columns(people: [sam, jo, eli, nora], pet: "Biscuit", today: today, fits: 5)
        XCTAssertEqual(week.map(\.name), ["Sam", "Jo", "Eli", "Nora", "Everyone"], "in the order they were added, then everyone's")
        XCTAssertEqual(week.map(\.who), ["s", "j", "e", "n", nil])
        // Each has a thing or two of their own, on its day within the seven, earliest first.
        XCTAssertEqual(week[0].events.map(\.title), ["Dentist", "Book club"])
        XCTAssertEqual(week[0].events.map(\.when), ["Tue 9 am", "Thu 7 pm"])
        XCTAssertEqual(week[2].events.map(\.title), ["Piano", "Art club", "Football"], "a child's week is the fullest")
        XCTAssertEqual(week[3].events.map(\.when), ["Fri 6 pm", "Sat 10 am"], "today's is first")
        XCTAssertEqual(week[4].events.map(\.title), ["Pizza night", "Biscuit: vet"], "the pet by its own name")
        for column in week {
            XCTAssertFalse(column.events.isEmpty)
            XCTAssertLessThanOrEqual(column.events.count, 3, "a week column shows three at most")
            XCTAssertTrue(column.events.allSatisfy { $0.day >= today && $0.day < today.adding(days: 7) })
            XCTAssertEqual(column.events, column.events.sorted { $0.day < $1.day })
        }
        // A narrower card keeps as many people as fit, and always everyone's; never fewer than two columns.
        XCTAssertEqual(ExampleWeek.columns(people: [sam, jo, eli, nora], pet: nil, today: today, fits: 3).map(\.name), ["Sam", "Jo", "Everyone"])
        XCTAssertEqual(ExampleWeek.columns(people: [sam, jo, eli, nora], pet: nil, today: today, fits: 1).map(\.name), ["Sam", "Everyone"])
        XCTAssertEqual(ExampleWeek.columns(people: [sam], pet: " ", today: today, fits: 5).last?.events.map(\.title), ["Pizza night", "Sunday lunch"])
        XCTAssertEqual(ExampleWeek.columns(people: [sam, jo, eli, nora, sam, jo], pet: nil, today: today, fits: 9).count, ExampleWeek.most)
        // The card: five columns at setup's own measure, fewer in the calendars' sheet, two in the narrowest window.
        XCTAssertEqual(MacExampleWeek.columns(fitting: 560), 5)
        XCTAssertEqual(MacExampleWeek.columns(fitting: 376), 3)
        XCTAssertEqual(MacExampleWeek.columns(fitting: 200), 2)
        XCTAssertEqual(ConnectWords.week(of: "The Riveras"), "The Riveras' week")
        XCTAssertEqual(ConnectWords.week(of: "  "), "Your week")
        XCTAssertEqual(ConnectWords.example, "An example, with your family's faces.")
    }

    func testTheConnectPageSaysOneThingAndSetupNeverMakesAnyoneWait() {
        XCTAssertEqual(ConnectWords.see, "See everyone's week together")
        XCTAssertEqual(ConnectWords.bringIn, "Bring in Apple, iCloud, Google or Outlook calendars from this Mac, private to your family.")
        XCTAssertEqual(ConnectWords.connect, "Connect calendars on this Mac")
        XCTAssertEqual(MacSetupView.turn, 0.2, "one of setup's screens gives way to the next, and setup to Today, in a fifth of a second")
    }

    func testAPaintingIsReadOnceAndKeptAndSetupHasNoDrawnPictures() throws {
        let night = try XCTUnwrap(MacAssets.bundledImage(named: "plate-night"), "the paintings are found by name")
        XCTAssertTrue(MacAssets.bundledImage(named: "plate-night") === night, "read once and kept")
        XCTAssertNil(MacAssets.bundledImage(named: "no-such-picture"))
        // Setup's pages are made of the family's own faces: the two drawn pictures are gone from the app.
        for gone in ["setup-calendars", "setup-invite"] {
            XCTAssertNil(MacAssets.bundledImage(named: gone))
            XCTAssertNil(Bundle.main.url(forResource: gone, withExtension: "png"))
        }
        XCTAssertEqual(MacSetupHeadline.size, 30, "the size the family's page says the household's name")
    }

    func testTheFirstDayCardIsKeptOnThisMacOnlyAndForgottenWithTheHousehold() {
        let day = Day(year: 2026, month: 12, day: 11)!
        FirstDay.forget()
        XCTAssertNil(FirstDay.started)
        XCTAssertFalse(FirstDay.dismissed)
        FirstDay.begin(today: day)
        XCTAssertEqual(FirstDay.started, day)
        FirstDay.dismissed = true
        XCTAssertTrue(FirstDay.dismissed)
        // Setting up again starts its week afresh.
        FirstDay.begin(today: day.adding(days: 30))
        XCTAssertEqual(FirstDay.started, day.adding(days: 30))
        XCTAssertFalse(FirstDay.dismissed)
        FirstDay.forget()
        XCTAssertNil(FirstDay.started)
    }

    func testSubscribedCalendarsComeLastAndFamilyFirstForNewEvents() {
        let g: [(account: String, calendars: [PhoneCalendar])] = [("Subscribed Calendars", []), ("iCloud", []), ("Gmail", [])]
        XCTAssertEqual(SetupWeekSteps.ordered(g).map(\.account), ["iCloud", "Gmail", "Subscribed Calendars"])
        func cal(_ id: String, _ name: String, key: String) -> CalendarInfo {
            CalendarInfo(id: id, name: name, colour: nil, whose: nil, account: nil, sentBy: nil, sentHere: true, senderRemoved: false,
                         shownAs: nil, readFrom: nil, readTo: nil, readAt: nil, key: key)
        }
        let targets = SetupWeekSteps.newEventTargets([cal("1", "Work", key: "w"), cal("2", "Family", key: "f"), cal("3", "Other", key: "o")],
                                                     usable: ["w", "f"])
        XCTAssertEqual(targets.map(\.name), ["Family", "Work"])
    }

    func testTheFirstCalendarScreenSaysMacAndSystemSettings() {
        XCTAssertEqual(ConnectWords.heading, "Everyone's week, in one place.")
        XCTAssertEqual(ConnectWords.sourceTitle, "Calendars on this Mac")
        XCTAssertTrue(ConnectWords.refusedLine.contains("System Settings"))
        XCTAssertEqual(ConnectWords.footer, "Your Mac keeps these up to date for everyone.")
    }

    // MARK: Inviting

    func testTheInviteNamesTheOneOtherGrownUpAndSaysWhatTheyCanDo() {
        let people = [person("p1", "Sam", kind: "adult"), person("p2", "Jo", kind: "adult"), person("p3", "Mia", kind: "child")]
        let others = InviteRules.otherGrownUps(people, me: "p1")
        XCTAssertEqual(others, ["Jo"])
        let w = SetupWords.invite(otherGrownUps: others, child: false)
        XCTAssertEqual(w.heading, "Invite Jo")
        XCTAssertEqual(w.line, "Send Jo a link. It works once, for a day.")
        XCTAssertEqual(SetupWords.grownUpCan, "They'll be able to do everything you can, including removing phones and making a new recovery code.")
        XCTAssertTrue(SetupWords.invite(otherGrownUps: others, child: true).line.hasPrefix("They'll see the family's week"))
        XCTAssertEqual(InviteRules.scanLine(otherGrownUps: others, child: false), "Jo scans this with their iPhone's camera.")
        XCTAssertEqual(SetupWords.shareMessage("The Riveras"), "Join the Riveras on Homefellow")
    }

    func testSideBySideFailuresAreSaidAndADeclineClosesQuietly() {
        XCTAssertNil(InviteRules.admitFailure(NearAdmitOutcome.notAdded(.declined), admittedOnce: false))
        XCTAssertEqual(InviteRules.admitFailure(NearAdmitOutcome.notAdded(.notFound), admittedOnce: false)?.notFound, true)
        XCTAssertEqual(InviteRules.admitFailure(NearAdmitOutcome.joinedWithoutAll, admittedOnce: true)?.words, NearWords.joinedWithoutAll)
        XCTAssertEqual(InviteRules.admitFailure(NearAdmitOutcome.cancelled, admittedOnce: true)?.words, NearWords.stoppedAfterAdmitting)
        XCTAssertEqual(InviteRules.sentHeading(household: "The Riveras", shared: nil, mine: false), "Their device has the Riveras' home.")
        XCTAssertEqual(InviteRules.sentHeading(household: "The Riveras", shared: "The kitchen screen", mine: false), "The kitchen screen has the Riveras' home.")
        XCTAssertEqual(NearWords.sharedNames, ["The kitchen screen", "The hall screen", "The family room screen"])
    }

    // MARK: Joining

    func testAJoinLinkFromTheWebOrTheAppIsAnInvite() {
        let invite = "hf1-abc-def-ghi"
        XCTAssertEqual(MacIncomingLink.invite(URL(string: "https://homefellow.org/join#\(invite)")!)?.invite, invite)
        XCTAssertEqual(MacIncomingLink.invite(URL(string: "homefellow://join?invite=\(invite)")!)?.invite, invite)
        XCTAssertNil(MacIncomingLink.invite(URL(string: "https://example.org/join#\(invite)")!))
        XCTAssertEqual(MacSetupWords.alreadyIn("The Riveras"), "You're already in the Riveras.")
    }

    func testAJoinThatFailsSaysWhyWithTheRightButton() {
        let used = CoreRefusal(code: .refused, message: "", mailboxSaid: "ticket_used", looksLike: nil)
        XCTAssertEqual(JoinRules.joinFailure(used), JoinRules.Failure(words: "This invite has been used or has run out. Ask for a new one.", retry: false))
        let offline = CoreRefusal(code: .offline, message: "", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(JoinRules.joinFailure(offline), JoinRules.Failure(words: "Joining needs a connection. Try again when you're online.", retry: true))
        XCTAssertEqual(JoinRules.listensFor, .seconds(600))
    }

    func testWhichOneAreYouOffersTheGrownUpsThoseWithoutADeviceFirst() {
        let people = [person("p1", "Sam", kind: "adult"), person("p2", "Jo", kind: "adult"), person("p3", "Mia", kind: "child")]
        let split = JoinRules.orderedAnswers(people, childsDevice: false, withPhones: ["p1"])
        XCTAssertEqual(split.first.map(\.name), ["Jo"])
        XCTAssertEqual(split.hasPhone.map(\.name), ["Sam"])
        let child = JoinRules.answers(people, childsDevice: true, withPhones: ["p1"])
        XCTAssertEqual(child.map(\.name), ["Jo", "Mia"], "a child's device: the children, and anyone without a device")
        XCTAssertEqual(JoinRules.downAsGrownUp("Jo"), "Jo is down as a grown-up. A grown-up can change that on Jo's page, then choose Jo again.")
        let refusal = CoreRefusal(code: .personAlreadySet, message: "", mailboxSaid: nil, looksLike: nil)
        XCTAssertEqual(JoinRules.answerFailure(refusal), "This Mac already says who it is.")
    }

    func testTheAddSheetOffersOnlyThoseWhoLiveHere() {
        let people = [person("p1", "Sam", kind: "adult"), person("p2", "Gran", kind: "adult", livesHere: false), person("p3", "Mia", kind: "child")]
        XCTAssertEqual(NearWhosePicker.people(from: people, childrenOnly: false).map(\.name), ["Sam", "Mia"])
        XCTAssertEqual(NearWhosePicker.people(from: people, childrenOnly: true).map(\.name), ["Mia"])
    }

    // MARK: Recovering

    func testRecoveryWordsArePastedSpreadAndChecked() {
        XCTAssertEqual(SetupWords.pastedWords("1. abandon\n2. ability\n3. able"), ["abandon", "ability", "able"])
        let empty = Array(repeating: "", count: 24)
        let (spread, next) = RecoverRules.spread("abandon ability ", at: 0, into: empty)
        XCTAssertEqual(Array(spread.prefix(2)), ["abandon", "ability"])
        XCTAssertEqual(next, 2)
        var words = Array(repeating: "abandon", count: 24)
        words[5] = "notaword"
        XCTAssertEqual(RecoverRules.notOnTheList(words), [5])
        XCTAssertEqual(RecoverRules.suggestions("aba"), ["abandon"])
        XCTAssertEqual(RecoverRules.suggestions("ab").count, 3)
        XCTAssertEqual(RecoverRules.refused, "These words don't open a household. If someone made a new code, ask them for an invite.")
    }

    func testAKeptKeyIsToldApartByWhenAndWhereItWasSetUp() {
        let a = KeptHousehold(household: "h1", name: "The Riveras", setAt: nil, setBy: nil)
        let b = KeptHousehold(household: "h2", name: "The Riveras", setAt: nil, setBy: nil)
        XCTAssertEqual(NearWords.keptLabel(a, among: [a]), "The Riveras")
        XCTAssertEqual(NearWords.keptLabel(a, among: [a, b]), "The Riveras, an earlier one")
        XCTAssertEqual(NearWords.keptKeyGrownUp, "Is this Mac a grown-up's?")
        XCTAssertEqual(NearWords.bringBack("The Riveras"), "Bring back the Riveras?")
    }

    // MARK: Waiting for a copy, and the recovery code

    func testCarryOnIsOfferedAfterAMinuteAndATwinIsNoticed() {
        let since = Date(timeIntervalSince1970: 1000)
        XCTAssertFalse(CopyStateLine.offersCarryOn(since: since, now: since.addingTimeInterval(30)))
        XCTAssertTrue(CopyStateLine.offersCarryOn(since: since, now: since.addingTimeInterval(61)))
        XCTAssertEqual(CopyStateLine.of(status(copyState: "waiting")), .waiting(since: nil))
        XCTAssertTrue(JoinRules.waitingForCopy(status(copyState: "waiting")))
        XCTAssertEqual(AddedBeforeCopy.twin(in: ["Nell", "nell", "Sam"], added: "Nell"), "Nell")
        XCTAssertNil(AddedBeforeCopy.twin(in: ["Nell", "Sam"], added: "Nell"))
    }

    func testSettingsSaysUntilTheWordsAreKeptAndNothingElseOffersThem() {
        XCTAssertTrue(RecoveryNudge.shows(status(hasRecoveryCode: false)))
        XCTAssertTrue(RecoveryNudge.shows(status(recoveryWaiting: true, hasRecoveryCode: true)))
        XCTAssertFalse(RecoveryNudge.shows(status(recoveryWaiting: false, hasRecoveryCode: true)))
        XCTAssertTrue(RecoveryCodeWords.opensOnWords(status(recoveryWaiting: true)))
        XCTAssertEqual(RecoveryCodeWords.makeNewQuestion, "Make a new recovery code? The old 24 words stop working, for everyone.")
        XCTAssertEqual(RecoveryCodeWords.keptIn(follows: false, signedIn: true), "In this Mac's keychain")
        XCTAssertEqual(RecoveryCodeWords.newStops,
                       "The words aren't kept on this Mac. If you've lost them, make a new code: the old ones stop working for everyone.")
        XCTAssertEqual(SetupWords.wordsAsText(["abandon", "ability"]), "1. abandon\n2. ability")
    }

    func testAfterARecoveryTheOldDeviceIsOfferedOnce() {
        let devices = [device("d1", person: "p1", thisDevice: true), device("d2", person: "p1"), device("d3", person: "p2"), device("d4", person: "p1", removed: true)]
        XCTAssertEqual(PhonesOffer.oldDevices(devices, me: "p1", recovered: true, answered: false).map(\.device), ["d2"])
        XCTAssertTrue(PhonesOffer.oldDevices(devices, me: "p1", recovered: true, answered: true).isEmpty)
        XCTAssertTrue(PhonesOffer.oldDevices(devices, me: "p1", recovered: false, answered: false).isEmpty)
    }

    // MARK: The window

    @MainActor
    func testSetupResumeKeepsTheMemberQuestionAheadOfANewerStep() {
        let model = MacSetupModel(stage: .start)
        model.restore("week:invite", personNeeded: true)
        XCTAssertEqual(model.stage, .join)
        XCTAssertEqual(model.joinResume, .which)
        model.restore("join:picture", personNeeded: false)
        XCTAssertEqual(model.joinResume, .picture)
        model.restore("week:connect", personNeeded: false)
        XCTAssertEqual(model.stage, .week)
        XCTAssertNil(model.joinResume)
        XCTAssertEqual(JoinStep.which.onEntry, "join:which")
        XCTAssertNil(JoinStep.hi.onEntry)
    }

    func testAStoredPictureStepResumesWithTheSameAppliedMember() throws {
        let old = #"""
        {
          "household": "The Riveras",
          "cast": [{"id":"sam","kind":"person","name":"Sam","role":"adult","picture":{"letter":{}}}],
          "beat": {"birthday":{"_0":"sam"}},
          "pets": "unknown", "cars": "none", "photoUsed": false,
          "applied": {"sam":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}
        }
        """#
        let restored = try JSONDecoder().decode(SetupDraft.self, from: Data(old.utf8))
        XCTAssertEqual(restored.beat, .picture("sam"))
        XCTAssertEqual(restored.me?.name, "Sam")
        XCTAssertEqual(restored.pets, .unknown)
        XCTAssertEqual(restored.cars, .none)
        XCTAssertEqual(restored.appliedOrder, [String(repeating: "a", count: 32)])
    }

    func testSetupStaysInTheWindowUntilItsLastStep() {
        XCTAssertTrue(MacRootView.showsSetup(phase: .notSetUp, underway: false, personNeeded: false))
        XCTAssertTrue(MacRootView.showsSetup(phase: .recovering(refused: false), underway: false, personNeeded: false))
        XCTAssertTrue(MacRootView.showsSetup(phase: .member, underway: true, personNeeded: false))
        XCTAssertTrue(MacRootView.showsSetup(phase: .member, underway: false, personNeeded: true))
        XCTAssertFalse(MacRootView.showsSetup(phase: .member, underway: false, personNeeded: false))
        XCTAssertFalse(MacRootView.showsSetup(phase: .removed, underway: true, personNeeded: false))
        XCTAssertEqual(MacSetupModel.stage(for: "week:invite", personNeeded: false), .week)
        XCTAssertEqual(MacSetupModel.stage(for: nil, personNeeded: false), .join)
        XCTAssertEqual(MacSetupModel.stage(for: "week:invite", personNeeded: true), .join)
        XCTAssertEqual(MacSetupModel.joinStep("join:hi"), .hi)
        XCTAssertEqual(MacSetupModel.joinStep(nil), .calendars)
    }

    func testCantOpenSaysTheIPhonesWordsForAMac() {
        XCTAssertEqual(OpeningFailure(OpenError.Failed(code: "schema_too_new", reason: "keys")).words(device: "Mac").heading, "Update Homefellow to open your home.")
        XCTAssertEqual(OpeningFailure(OpenError.Failed(code: "keys", reason: "storage")).words(device: "Mac").heading, "Unlock your Mac to open your home.")
        XCTAssertEqual(OpeningFailure(OpenError.Failed(code: "damaged_store", reason: "boom")).words(device: "Mac").line,
                       "Try opening it again. If this keeps happening, you can reset this device's local copy and rejoin your household.")
    }

    // MARK: Recheck: behaviour, not only words

    @MainActor
    func testTheHouseholdStartsOnlyAtTheTurnAndEveryoneGoesInOnceEvenOnARetry() async throws {
        let runner = RecordingRunner()
        let store = HomeStore(runner: runner, preview: true)
        var d = SetupDraft()
        d.nameHousehold("The Riveras")
        d.addMe("Sam")
        d.setPicture(d.me!.id, .face("person-03"))
        d.addPerson("Mia")
        let mia = d.cast.last!.id
        d.setRole(mia, "child")
        d.setPicture(mia, nil)
        d.thatsEveryone()
        d.answerPets(true)
        d.addPet("Biscuit")
        d.setPetKind(d.cast.last!.id, "dog")
        d.setPicture(d.cast.last!.id, nil)
        d.answerMorePets(false)
        d.answerCars(false)
        XCTAssertEqual(d.beat, .turned)
        XCTAssertTrue(runner.names.isEmpty, "nothing is sent while the family's page is being written")

        var applied: [String: RowID] = [:]
        _ = try await SetupApply.run(d, store: store, mailbox: "https://mailbox.example.org") { applied = $0 }
        let start = try XCTUnwrap(runner.all("start").first)
        XCTAssertEqual(start["household"] as? String, "The Riveras")
        XCTAssertEqual(start["name"] as? String, "Sam")
        XCTAssertEqual(start["device_name"] as? String, "Sam's Mac")
        let adds = runner.all("add_entity")
        XCTAssertEqual(adds.compactMap { ($0["entity"] as? [String: Any])?["name"] as? String }, ["Mia", "Biscuit"])
        XCTAssertEqual(adds.first?["id"] as? String, "setup-add-\(mia)", "each add carries its person's own token")
        let lists = try XCTUnwrap(runner.all("set_household").last?["change"] as? [String: Any])
        XCTAssertEqual(lists["people_list"] as? String, "complete")
        XCTAssertEqual(lists["animals_list"] as? String, "complete")
        XCTAssertEqual(lists["vehicles_list"] as? String, "none")
        XCTAssertTrue(store.setupUnderway, "setup stays in the window until its last step")

        // Stopped part-way and run again: nobody is started or added twice.
        d.applied = applied
        let before = runner.names.count
        _ = try await SetupApply.run(d, store: store, mailbox: "https://mailbox.example.org") { _ in }
        let again = runner.names.dropFirst(before)
        XCTAssertFalse(again.contains("start"))
        XCTAssertFalse(again.contains("add_entity"))
        store.finishSetup()
    }

    func testNoCalendarsOnThisMacSaysSoAndCarriesOn() {
        XCTAssertEqual(MacConnectCalendarsPage.afterAsking(.full, calendars: 0), .noCalendars)
        XCTAssertEqual(MacConnectCalendarsPage.afterAsking(.full, calendars: 3), .list)
        XCTAssertEqual(MacConnectCalendarsPage.afterAsking(.denied, calendars: 3), .refused)
        XCTAssertEqual(MacConnectCalendarsPage.afterAsking(.addOnly, calendars: 0), .refused)
        XCTAssertEqual(ConnectWords.none, "This Mac has no calendars yet.")
        // Stale switched-on calendar keys must never skip the connect prompt when TCC access was reset or denied.
        XCTAssertFalse(PhoneCalendars.hasNothingToConnect(access: .notAsked, switchedOn: ["cal-1"], alreadyHere: []))
        XCTAssertFalse(PhoneCalendars.hasNothingToConnect(access: .denied, switchedOn: ["cal-1"], alreadyHere: []))
        XCTAssertFalse(PhoneCalendars.hasNothingToConnect(access: .addOnly, switchedOn: [], alreadyHere: ["cal-2"]))
        XCTAssertTrue(PhoneCalendars.hasNothingToConnect(access: .full, switchedOn: ["cal-1"], alreadyHere: []))
        XCTAssertTrue(PhoneCalendars.hasNothingToConnect(access: .full, switchedOn: [], alreadyHere: ["cal-2"]))
        XCTAssertFalse(PhoneCalendars.hasNothingToConnect(access: .full, switchedOn: [], alreadyHere: []))
    }

    func testTheSameCalendarQuestionIsInTheIPhonesWords() {
        XCTAssertEqual(SameCalendarWords.question, "Is this the same calendar?")
        XCTAssertEqual(SameCalendarWords.line("Family"), "Family is already here, from another device.")
        XCTAssertEqual(SameCalendarWords.same, "The same calendar")
        XCTAssertEqual(SameCalendarWords.different, "A different one")
    }

    func testFacesSomeoneElseHasComeLastInThePictureChoice() {
        let own = FaceTrayOrder.own(for: .person, kind: "adult")
        guard own.count > 2 else { return XCTFail("needs the bundled faces") }
        let taken = own[0].id
        let ordered = FaceTrayOrder.usedLast(own, used: [taken])
        XCTAssertEqual(ordered.last?.id, taken)
        XCTAssertEqual(ordered.count, own.count)
        XCTAssertEqual(ordered.first?.id, own[1].id)
    }

    func testAFailedAddOnAMacSaysToPasteTheCodeAgain() {
        XCTAssertEqual(InviteRules.tryAgain, "Paste the code again")
        let words = InviteRules.admitFailure(NearFailure.wrongCode, admittedOnce: false)?.words ?? ""
        XCTAssertFalse(words.contains("Scan"))
        XCTAssertEqual(words, "That code didn't match. Copy the code from the other device and paste it again.")
    }

    func testAnInviteThatCantBeMadeSaysItNeedsAConnection() {
        struct Odd: Error {}
        XCTAssertEqual(InviteRules.inviteFailure(Odd()), "Inviting needs a connection.")
        XCTAssertEqual(InviteRules.inviteFailure(CoreRefusal(code: .offline, message: "", mailboxSaid: nil, looksLike: nil)), "Inviting needs a connection.")
    }

    @MainActor
    func testClickingTheJoinedNotificationOpensPeopleAndDevices() {
        XCTAssertEqual(MacJoinedNotice.tab, "people")
        XCTAssertTrue(MacSettingsTabs.all.contains(MacJoinedNotice.tab))
        XCTAssertEqual(MacSettingsTabs.title(MacJoinedNotice.tab), "People and devices")
        // The Core's Reminders posts `.openPhones` for a click on the notification it marked "opens: phones".
        XCTAssertEqual(Notification.Name.openPhones.rawValue, "org.homefellow.openPhones")
    }
}
