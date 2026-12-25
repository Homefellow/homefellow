import XCTest
@testable import Homefellow

/// Setup's own logic: the order of the beats, what the page says, the draft kept on the phone, the invite's link,
/// the words, the wheels and the faces' order.
final class SetupTests: XCTestCase {
    func testTheBeatsGoInTheDesignsOrder() {
        var d = SetupDraft()
        XCTAssert(d.beat == .household, "starts on the household")
        d.nameHousehold("  ")
        XCTAssert(d.beat == .household, "a blank name doesn't move on")
        d.nameHousehold(" The Riveras ")
        XCTAssert(d.household == "The Riveras" && d.beat == .you, "the household's name is kept trimmed")
        d.addMe("Sam")
        let sam = d.me!.id
        XCTAssert(d.beat == .picture(sam) && d.me?.role == "adult", "Add me asks your picture: no birthday in setup")
        XCTAssert(d.line(for: d.me!) == "That's you.", "you are That's you.")
        d.setPicture(sam, nil)
        XCTAssert(d.me?.picture == .letter && d.beat == .whoElse, "Next keeps the letter")
        d.addPerson("Jo")
        let jo = d.cast[1].id
        XCTAssert(d.beat == .role(jo), "Add Jo asks who Jo is")
        d.setRole(jo, nil)
        XCTAssert(d.member(jo)?.role == nil && d.beat == .picture(jo), "Skip leaves who they are unsaid")
        XCTAssertNil(d.line(for: d.member(jo)!), "nothing said, no line")
        d.setPicture(jo, .face("person-07"))
        XCTAssert(d.member(jo)?.picture == .face("person-07") && d.beat == .whoElse, "a face is the whole answer")
        d.edit(jo)
        XCTAssert(d.beat == .role(jo) && d.editing == jo && d.resume == .whoElse, "tapping Jo opens her beats again")
        d.setRole(jo, "adult"); d.setPicture(jo, nil)
        XCTAssert(d.beat == .whoElse && d.editing == nil && d.member(jo)?.role == "adult", "an edit goes back where setup was")
        d.addPerson("Eli"); let eli = d.cast[2].id
        d.edit(eli); d.remove(eli)
        XCTAssert(d.member(eli) == nil && d.beat == .whoElse, "Remove Eli takes him off and goes back")
        d.thatsEveryone()
        XCTAssert(d.beat == .pets, "That's everyone asks about pets")
        d.answerPets(nil)
        XCTAssert(d.pets == .unknown && d.beat == .cars, "Skip on pets leaves them unknown")
        d.back()
        d.answerPets(true); d.addPet("Biscuit"); let biscuit = d.cast.last!.id
        d.setPetKind(biscuit, "dog")
        XCTAssert(d.line(for: d.member(biscuit)!) == "The dog." && d.beat == .picture(biscuit), "Biscuit is the dog")
        d.setPicture(biscuit, nil); d.answerMorePets(false)
        XCTAssert(d.pets == .complete && d.beat == .cars, "No more pets is all of them")
        d.answerCars(true); d.addCar("The Honda"); let honda = d.cast.last!.id
        d.setCarKind(honda, "car")
        XCTAssert(d.member(honda)?.picture == .face("thing-vehicle-car") && d.line(for: d.member(honda)!) == "The car.", "a car gets the small car")
        d.answerMoreCars(false)
        XCTAssert(d.beat == .turned && d.cars == .complete, "the last answer turns the page")
        var none = SetupDraft(); none.answerPets(false); none.answerCars(false)
        XCTAssert(none.pets == .none && none.cars == .none, "No records none")
    }

    func testReopeningSetupDistinguishesPendingIdentityFromTheSavedQuestion() {
        XCTAssertEqual(SetupModel.stage(for: "week:invite", personNeeded: true), .join)
        XCTAssertEqual(SetupModel.stage(for: "week:calendars", personNeeded: false), .week)
        for step in [JoinStep.which, .picture, .hi, .calendars] {
            XCTAssertEqual(SetupModel.joinStep(step.rawValue), step)
        }
        XCTAssertEqual(SetupModel.joinStep(nil), .calendars)
        XCTAssertEqual(SetupModel.joinStep("invite"), .calendars)
        XCTAssertEqual(JoinStep.which.onEntry, "join:which")
        XCTAssertEqual(JoinStep.calendars.onEntry, "join:calendars")
        XCTAssertNil(JoinStep.picture.onEntry)
        var draft = SetupDraft()
        XCTAssertFalse(draft.hasProgress)
        draft.nameHousehold("The Riveras")
        XCTAssertTrue(draft.hasProgress)
    }

    func testDamagedDraftIsNotRewrittenOrAssignedReplacementIDs() throws {
        let suite = "setup-tests-" + UUID().uuidString
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        var draft = SetupDraft()
        draft.nameHousehold("The Riveras")
        draft.addMe("Sam")
        let original = try XCTUnwrap(draft.me)
        draft.cast.append(original)
        draft.save(defaults)
        let data = try XCTUnwrap(defaults.data(forKey: "setup.draft"))
        XCTAssertNil(SetupDraft.load(defaults))
        XCTAssertEqual(defaults.data(forKey: "setup.draft"), data)
        draft.cast = [original]
        draft.setPicture(original.id, .photo("folder/file.jpg"))
        draft.save(defaults)
        XCTAssertNil(SetupDraft.load(defaults))
        draft.setPicture(original.id, .photo("family.jpg"))
        draft.save(defaults)
        XCTAssertEqual(SetupDraft.load(defaults), draft)
    }

    func testWhatsSaidIsKeptAsItsGiven() {
        var d = SetupDraft()
        d.nameHousehold("The Riveras")
        d.addMe("Sam")
        let defaults = UserDefaults(suiteName: "setup-tests")!
        d.save(defaults)
        XCTAssert(SetupDraft.load(defaults) == d, "the draft comes back whole")
        SetupDraft.clear(defaults)
        XCTAssert(SetupDraft.load(defaults) == nil, "cleared, nothing comes back")
    }

    func testTheInviteLinkHoldsTheInviteAndNothingElse() {
        let invite = "hf1-abcd1234-efgh5678-6874747073"
        let link = InviteLink(invite: invite)
        let parts = URLComponents(url: link.url, resolvingAgainstBaseURL: false)
        XCTAssertEqual(parts?.queryItems?.map(\.name), ["invite"], "no household's name, no people")
        XCTAssertFalse(link.url.absoluteString.contains("Riveras"))
        XCTAssertEqual(InviteLink(link.url.absoluteString), link, "a link reads back as written")
        XCTAssertEqual(InviteLink(invite), link, "the bare invite is an invite")
        let old = "homefellow://join?invite=\(invite)&home=The%20Riveras&who=W3sibmFtZSI6IkpvIn1d"
        XCTAssertEqual(InviteLink(old), link, "an older link with more in it still joins, its extras ignored")
        XCTAssertNil(InviteLink("hello"))
        XCTAssertNil(InviteLink("https://example.com/join?invite=\(invite)"), "other text isn't an invite")
        XCTAssertEqual(InviteLink("Join the Riveras on Homefellow \(link.url.absoluteString)"), link, "a link inside a message is found")
        XCTAssertNil(InviteLink(String(repeating: "a", count: 9000)), "a huge text isn't read")
    }

    func testTheWordsAreTheDesigns() {
        XCTAssert(SetupWords.possessive("The Riveras") == "The Riveras'" && SetupWords.possessive("Sam") == "Sam's", "The Riveras' week")
        XCTAssert(SetupWords.bringingIn("The Riveras") == "Bringing in the Riveras' home…", "Bringing in the Riveras' home…")
        XCTAssert(SetupWords.invite(otherGrownUps: ["Jo"], child: false).heading == "Invite Jo", "Invite Jo for one other grown-up")
        XCTAssert(SetupWords.invite(otherGrownUps: ["Jo", "Gran"], child: false).heading == "Invite someone", "Invite someone otherwise")
        let today = Day(year: 2026, month: 11, day: 24)!, zone = TimeZone(identifier: "America/Chicago")!
        XCTAssert(SetupWords.lastSeen(Moment(today.start(in: zone).addingTimeInterval(3600)), today: today, zone: zone) == "Here today", "Here today")
        XCTAssert(SetupWords.lastSeen(Moment(today.adding(days: -3).start(in: zone).addingTimeInterval(3600)), today: today, zone: zone) == "Here 3 days ago", "Here 3 days ago")
        XCTAssert(SetupWords.pastedWords("1. abandon\n2. ability, able") == ["abandon", "ability", "able"], "pasted words split")
        XCTAssert(RecoveryWords.all.count == 2048 && RecoveryWords.known.contains("zoo"), "the word list is whole")
    }

    func testTheFacesComeInTheLikeliestOrder() {
        let child = FaceTrayOrder.faces(for: .person, kind: "child")
        XCTAssert(child.first.map { $0.group == "children" || $0.group == "babies" } ?? false, "children first for a child")
        XCTAssertEqual(FaceTrayOrder.faces(for: .animal, kind: "dog").first?.kind, "animal", "animals first for a pet")
        XCTAssertFalse(FaceTrayOrder.faces(for: .person, kind: "adult").contains { $0.id == Faces.household }, "the lit house isn't offered")
    }

}

@MainActor
final class LightsOnTests: XCTestCase {
    func testStarterAndDefaultsEvenWhenChildWasEnteredFirst() throws {
        var draft = SetupDraft()
        draft.household = "The Riveras"
        draft.add(" Eli ", to: .children)
        XCTAssertFalse(draft.ready)
        XCTAssertNil(draft.you)
        draft.add("Sam", to: .adults)
        draft.add("Jo", to: .adults)
        XCTAssertTrue(draft.ready)
        XCTAssertEqual(draft.you?.name, "Sam")
        XCTAssertEqual(draft.me?.id, draft.you?.id)
        XCTAssertTrue(draft.hasChildren)
        XCTAssertEqual(draft.pets, .unknown)
        XCTAssertEqual(draft.cars, .unknown)
        let data = try JSONEncoder().encode(draft)
        XCTAssertEqual(try JSONDecoder().decode(SetupDraft.self, from: data), draft)
    }

    func testNoPetsIsReversibleAndAllColoursAreAvailable() {
        var draft = SetupDraft()
        draft.toggleNoPets()
        XCTAssertEqual(draft.pets, .none)
        draft.toggleNoPets()
        XCTAssertEqual(draft.pets, .unknown)
        draft.toggleNoPets()
        draft.add("Biscuit", to: .pets)
        draft.toggleNoPets()
        XCTAssertEqual(draft.pets, .unknown)
        XCTAssertFalse(draft.hasChildren)
        for i in 1..<10 { draft.add("Pet \(i)", to: .pets) }
        XCTAssertEqual(Set(draft.cast.compactMap(\.colour)).count, 10)
        draft.add("  ", to: .pets)
        XCTAssertEqual(draft.cast.count, 10)
    }

    func testCalendarHintsUseWholeWordsAndResolveAmbiguity() {
        let people = [("sam", "Sam"), ("jo", "Jo Rivera")]
        func hint(_ name: String) -> CalendarOwner? {
            CalendarOwner.suggested(name: name, account: "", people: people, me: "sam")
        }
        XCTAssertEqual(hint("Jó school"), .person("jo"))
        XCTAssertEqual(hint("Jobs"), .person("sam"))
        XCTAssertEqual(hint("Jo and Sam · family"), .family)
        XCTAssertNil(CalendarOwner.family.id)
    }

    func testWelcomeStopsAfterSevenLocalDays() {
        let first = Day("2026-12-12")!
        XCTAssertFalse(SetupLocal.withinWeek(started: nil, today: first))
        XCTAssertFalse(SetupLocal.withinWeek(started: first, today: first.adding(days: -1)))
        XCTAssertTrue(SetupLocal.withinWeek(started: first, today: first.adding(days: 6)))
        XCTAssertFalse(SetupLocal.withinWeek(started: first, today: first.adding(days: 7)))
        XCTAssertEqual(SetupLocal.greeting("The Riveras"), "Welcome home, Riveras.")
    }
}
