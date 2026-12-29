import XCTest
@testable import Homefellow

// The adding sheet's state with no screen and no core: its steps, going back by a chip, saving early, Something
// else, who a helper is for, the one search, and the exact call the core receives. Run with
// `python3 harness/app.py test`.

final class AddFlowTests: XCTestCase {
    private let biscuit = "b0000000000000000000000000000001"
    private let pepper = "b0000000000000000000000000000002"
    private let nora = "a0000000000000000000000000000003"
    private var names: [RowID: String] { [biscuit: "Biscuit", pepper: "Pepper", nora: "Nora"] }

    func testSavedLookupHasRoomAndSubjectBeforeTheCreateShortcut() {
        let unit = Found(id: "f", name: "Furnace", matched: "Air filter · 16x25x1", entityType: .appliance, kind: "furnace", gone: false, score: 94)
        let vet = Found(id: "p", name: "Paws & Claws", matched: "Biscuit's vet", entityType: .provider, kind: "vet", gone: false, score: 85)
        let rows = AddSearch.results("filters", found: [unit, vet]) { id in
            id == "f" ? EntitySummary(id: id, name: "Furnace", picture: nil, kind: "furnace", kindLabel: "Furnace",
                                      entityType: .appliance, location: "Basement") : nil
        }
        XCTAssertEqual(rows.prefix(3).map(\.action), [.open("f"), .open("p"), .airFilter])
        XCTAssertEqual(rows.prefix(2).map(\.detail), ["Basement · Air filter · 16x25x1", "Biscuit's vet"])
        for (alias, key) in [("HVAC filters", "filter size"), ("washing machines", "washer"),
                             ("medical insurance", "health insurance"), ("auto insurance", "car insurance"), ("veterinarian", "vet")] {
            XCTAssertNotNil(AddSearch.kinds(alias).first, alias)
            XCTAssertEqual(AddSearch.kinds(alias).first?.action, AddSearch.kinds(key).first?.action, alias)
        }
    }

    func testOnlyTheCurrentLookupCanSupplyRows() {
        let key = HouseholdLookup.Request(query: "vet", revision: 3, retry: 0)
        let value = HouseholdLookup(request: key, failed: true)
        XCTAssertTrue(value.current(key)?.failed == true)
        XCTAssertNil(value.current(.init(query: "vet", revision: 3, retry: 1)))
        XCTAssertNil(value.current(.init(query: "vet", revision: 4, retry: 0)))
        XCTAssertNil(value.current(.init(query: "", revision: 3, retry: 0)))
        XCTAssertNil(value.current(.init(query: "vent", revision: 3, retry: 0)))
    }

    func testStepsOpenInOrderAndAChipGoesBackToItsStep() {
        var d = AddDraft(root: .helperDoes)
        XCTAssertEqual(d.current, .helperDoes)
        d.chooseDoes("vet")
        XCTAssertEqual(d.stack, [.helperDoes, .helperWho])
        d.typed("Riverside Vets")
        d.toggle(.entity(biscuit))
        XCTAssertEqual(d.stack, [.helperDoes, .helperWho, .helperFor])
        d.push(.helperReview)
        d.push(.helperReview)
        XCTAssertEqual(d.path, [.helperWho, .helperFor, .helperReview], "a step already showing isn't opened twice")
        let said = d.said(names: names)
        XCTAssertEqual(said.map(\.words), ["Vet", "Biscuit"])
        XCTAssertEqual(said.map(\.step), [.helperDoes, .helperFor])
        // Going back by the first chip keeps the later answers, and their chips, while they still fit.
        var back = d
        back.go(to: .helperDoes)
        XCTAssertEqual(back.said(names: names).map(\.words), ["Vet", "Biscuit"])
        // "Biscuit" goes back to Who for, closing what came after.
        d.go(to: .helperFor)
        XCTAssertEqual(d.current, .helperFor)
        XCTAssertEqual(d.path, [.helperWho, .helperFor])
        // "Vet" goes back to the first step; what was said stays.
        d.go(to: .helperDoes)
        XCTAssertEqual(d.path, [])
        XCTAssertEqual(d.helper.name, "Riverside Vets")
    }

    func testSaveNowNeedsANameAndDoesNotCompeteWithTheMainSave() {
        var d = AddDraft(root: .helperDoes)
        XCTAssertFalse(d.canSave)
        XCTAssertFalse(d.showsSaveNow(on: .helperDoes))
        d.chooseDoes("plumber")
        XCTAssertFalse(d.canSave, "a placeholder is not a provider name")
        XCTAssertEqual(d.thingName, "Your plumber")
        XCTAssertEqual(d.addButton, "Add your plumber")
        d.typed("  ")
        XCTAssertEqual(d.current, .helperWho, "a blank name does nothing")
        d.typed("Brightwater Plumbing")
        XCTAssertTrue(d.canSave)
        XCTAssertTrue(d.showsSaveNow(on: .helperFor))
        d.go(to: .helperWho)
        XCTAssertTrue(d.showsSaveNow(on: .helperWho))
        d.typingName = true
        XCTAssertFalse(d.showsSaveNow(on: .helperWho), "while typing, Next is the step's button")
        XCTAssertFalse(d.showsSaveNow(on: .helperFor))
        XCTAssertFalse(d.showsSaveNow(on: .helperReview))
        // Saving early from "Which one?": a name alone links nobody.
        guard case .add(let new, let with) = HelperSaving.call(d.helper) else { return XCTFail("nothing to save") }
        XCTAssertEqual(new.name, "Brightwater Plumbing")
        XCTAssertTrue(with.looksAfter.isEmpty)
    }

    func testWhoItsForStartsByKindAndTheHouseholdStandsAlone() {
        var d = AddDraft(root: .helperDoes)
        d.chooseDoes("vet")
        XCTAssertEqual(d.helper.forWhom, [], "the family chooses which pets visit this vet")
        d.go(to: .helperDoes)
        d.chooseDoes("vet")
        d.toggle(.entity(biscuit))
        d.go(to: .helperDoes)
        d.chooseDoes("vet")
        XCTAssertEqual(d.helper.forWhom, [.entity(biscuit)], "the same kind again keeps what was picked")
        d.go(to: .helperDoes)
        d.chooseDoes("internet")
        XCTAssertEqual(d.helper.forWhom, [], "a new kind starts afresh")
        d.toggle(.household)
        d.toggle(.entity(nora))
        XCTAssertEqual(d.helper.forWhom, [.entity(nora)], "someone picked ends the household")
        d.toggle(.household)
        XCTAssertEqual(d.helper.forWhom, [.household])
        d.toggle(.household)
        XCTAssertEqual(d.helper.forWhom, [])
        d.go(to: .helperDoes)
        d.chooseDoes("doctor")
        XCTAssertEqual(d.helper.forWhom, [], "a doctor's people are picked by the family")
        XCTAssertEqual(AddDraft.whom([.household, .entity(nora), .entity("gone")], names: names), ["The household", "Nora"])
    }

    func testSomethingElseAndTheWordsOfEachKind() {
        var d = AddDraft(root: .helperDoes)
        d.chooseDoes("other")
        XCTAssertNil(d.thingName)
        XCTAssertFalse(d.canSave, "something else needs a name typed")
        XCTAssertEqual(HelperKinds.whichQuestion("other"), "Who are they?")
        XCTAssertEqual(HelperKinds.whichQuestion("vet"), "Which vet?")
        XCTAssertEqual(HelperKinds.whichQuestion("internet"), "Who's your internet with?")
        XCTAssertEqual(HelperKinds.whichQuestion("heating_and_cooling"), "Who looks after your heating and cooling?")
        XCTAssertEqual(HelperKinds.forQuestion("plumber"), "Who is it for?")
        XCTAssertEqual(HelperKinds.forQuestion("dentist"), "Who do they look after?")
        XCTAssertEqual(HelperKinds.unnamed("electrician"), "Your electrician")
        XCTAssertEqual(HelperKinds.unnamed("internet"), "Your internet")
        XCTAssertNil(HelperKinds.unnamed("other"))
        XCTAssertEqual(HelperKinds.kind("zookeeper")?.label, "Something else", "a word from a newer phone")
        d.typed("Gran's friend Ada")
        XCTAssertEqual(d.addButton, "Add Gran's friend Ada")
        d.helper.name = "The Millbrook and Easton Animal Hospital"
        XCTAssertEqual(d.addButton, "Add this one")
        d.helper.does = "vet"
        XCTAssertEqual(d.addButton, "Add this vet")
        let ids = HelperKinds.all.map(\.id)
        XCTAssertEqual(Set(ids).count, ids.count, "no kind twice")
        XCTAssertTrue(["plumber", "electrician", "handyman", "heating_and_cooling"].allSatisfy(ids.contains))
        XCTAssertTrue(HelperKinds.all.allSatisfy { HomeWords.helperTaps.map(\.id).contains($0.id) }, "every tile is a word the core knows")
    }

    func testWhatMapsOrAContactBringsAndWhatTheCoreReceives() throws {
        var d = AddDraft(root: .search)
        d.path = [.helperDoes]
        d.chooseDoes("vet")
        d.toggle(.entity(biscuit))
        d.found(FoundHelper(name: "Riverside Vets", phone: "(555) 010-4417", address: "214 Alder Road", website: "riversidevets.example"), from: .maps)
        XCTAssertEqual(d.stack, [.search, .helperDoes, .helperWho, .helperFor])
        d.push(.helperReview)
        d.helper.account = "  4471 "
        guard case .add(let new, let with) = HelperSaving.call(d.helper) else { return XCTFail("nothing to save") }
        let entity = try json(new)
        XCTAssertEqual(entity["name"] as? String, "Riverside Vets")
        let fields = try XCTUnwrap(entity["fields"] as? [String: Any])
        XCTAssertEqual(fields["type"] as? String, "provider")
        XCTAssertEqual(fields["does"] as? String, "vet")
        XCTAssertEqual(fields["account"] as? String, "4471")
        XCTAssertNil(fields["email"], "nothing said is left out, not emptied")
        let w = try json(with)
        let uses = try XCTUnwrap(w["looks_after"] as? [[String: Any]])
        XCTAssertEqual(uses.count, 1)
        XCTAssertEqual(uses[0]["entity"] as? String, biscuit)
        XCTAssertEqual(uses[0]["job"] as? String, "vet")
        XCTAssertEqual(d.addedNote, "Added Riverside Vets")
    }

    func testATypedNameLetsGoOfWhatMapsOrAContactBrought() {
        var d = AddDraft(root: .helperDoes)
        d.chooseDoes("plumber")
        d.found(FoundHelper(name: "Plumb House", phone: "(202) 555-0118", address: "14 Example Lane", website: "plumbhouse.example"), from: .maps)
        d.go(to: .helperWho)
        d.typed("Brightwater Plumbing")
        XCTAssertEqual([d.helper.phone, d.helper.address, d.helper.website], ["", "", ""], "Plumb House's phone and address don't follow another name")
        XCTAssertEqual(d.helper.source, .typed)
        guard case .add(let new, _) = HelperSaving.call(d.helper), case .provider(let f) = new.fields else { return XCTFail("not an add") }
        XCTAssertEqual(f.phone, .keep)
        // The same name typed again keeps them: they're still that business's.
        d.found(FoundHelper(name: "Jo Rivera", phone: "(202) 555-0142"), from: .contacts("Jo Rivera"))
        d.go(to: .helperWho)
        d.typed("Jo Rivera")
        XCTAssertEqual(d.helper.phone, "(202) 555-0142")
        // Changing the kind keeps a name already given.
        d.go(to: .helperDoes)
        d.chooseDoes("electrician")
        XCTAssertEqual(d.helper.name, "Jo Rivera")
    }

    func testOneAlreadyHereTakesOnMoreAndATypedNameForgetsItsCard() {
        var d = AddDraft(root: .helperDoes)
        d.chooseDoes("dentist")
        d.chooseExisting("p0000000000000000000000000000001", name: "Hollis Family Dental")
        XCTAssertNil(HelperSaving.call(d.helper), "nobody to look after yet")
        d.toggle(.entity(nora))
        d.toggle(.household)
        d.toggle(.entity(nora))
        guard case .uses(let provider, let entities, let job) = HelperSaving.call(d.helper) else { return XCTFail("not uses") }
        XCTAssertEqual(provider, "p0000000000000000000000000000001")
        XCTAssertEqual(entities, [nora])
        XCTAssertEqual(job, "dentist")
        // Changing their mind to someone new, typed: the one already here is let go.
        d.go(to: .helperWho)
        d.typed("Bright Smiles")
        XCTAssertNil(d.helper.existing)
        guard case .add = HelperSaving.call(d.helper) else { return XCTFail("not an add") }
    }

    func testTheOneSearch() {
        XCTAssertEqual(AddSearch.starts.map(\.title), ["Someone who helps", "A car or bike", "Something at home", "A pet", "Someone"])
        XCTAssertEqual(AddSearch.kinds("vet").first?.action, .helper("vet"))
        XCTAssertEqual(AddSearch.kinds("daycare").first?.action, .helper("childcare"))
        XCTAssertEqual(AddSearch.kinds("wifi").first?.action, .helper("internet"))
        for name in ["Boiler", "Microwave", "Freezer"] {
            let action = AddSearch.kinds(name.lowercased()).first?.action
            XCTAssertEqual(action, .appliance(kind: "other", brand: nil, name: name))
            if let action {
                var draft = AddDraft(root: .search)
                draft.start(action, subject: nil, direct: true)
                XCTAssertEqual(draft.appliance.name, name)
                XCTAssertTrue(draft.canSave)
            }
        }
        XCTAssertEqual(Array(AddSearch.kinds("hvac").map(\.action).prefix(2)), [.helper("heating_and_cooling"), .appliance(kind: "furnace", brand: nil)])
        XCTAssertEqual(AddSearch.kinds("carrier").first?.action, .appliance(kind: "furnace", brand: "Carrier"))
        XCTAssertEqual(AddSearch.kinds("pilot").first?.action, .vehicle(kind: "car", make: "Honda", model: "Pilot"))
        XCTAssertEqual(AddSearch.kinds("honda").first?.action, .vehicle(kind: "car", make: "Honda", model: nil))
        XCTAssertEqual(AddSearch.kinds("puppy").first?.action, .form(.pet, kind: "dog"), "a puppy is a dog: New pet opens with Dog chosen (home-pages-175)")
        XCTAssertEqual(AddSearch.kinds("  "), [])
        XCTAssertEqual(AddSearch.kinds("zumba coach"), [])
        let paws = Found(id: "p", name: "Paws & Claws", matched: "vet", entityType: .provider, kind: "vet", gone: false, score: 90)
        let sold = Found(id: "s", name: "The Sienna", matched: "vet", entityType: .vehicle, kind: "car", gone: true, score: 50)
        let r = AddSearch.results("vet", found: [paws, sold])
        XCTAssertEqual(r.first?.action, .open("p"), "what's already here comes first")
        XCTAssertEqual(r.first?.detail, "Already here, vet")
        XCTAssertFalse(r.contains { $0.action == .open("s") }, "something gone isn't offered")
        XCTAssertEqual(AddSearch.helperFound(r), "vet")
        XCTAssertNil(AddSearch.helperFound(AddSearch.results("fridge", found: [])))
        XCTAssertLessThanOrEqual(AddSearch.results("a", found: []).count, 9)
    }

    private func json(_ value: some Encodable) throws -> [String: Any] {
        let data = try CoreJSON.encoder.encode(value)
        return try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: Any])
    }
}

final class AddVehicleTests: XCTestCase {
    func testAKindGoesOnToItsMakeOrIsEnoughToAdd() {
        var d = AddDraft(root: .vehicleKind)
        XCTAssertFalse(d.chooseKind("car"))
        XCTAssertEqual(d.current, .vehicleMake)
        XCTAssertEqual(d.thingName, "The car")
        XCTAssertTrue(d.canSave, "a car's kind is enough")
        XCTAssertTrue(d.showsSaveNow(on: .vehicleMake))
        d.go(to: .vehicleKind)
        XCTAssertTrue(d.chooseKind("boat"), "a boat has no make to ask")
        XCTAssertEqual(d.vehicle.drawing, .boat)
        XCTAssertTrue(d.chooseKind("other"))
        XCTAssertNil(d.thingName)
        XCTAssertFalse(d.canSave)
        XCTAssertEqual(VehicleSaving.add(d.vehicle)?.name, "The vehicle")
    }

    func testMakeModelAndYearAndGoingBackByAChip() {
        var d = AddDraft(root: .vehicleKind)
        d.chooseKind("car")
        XCTAssertFalse(d.chooseMake("Honda"))
        XCTAssertFalse(d.chooseModel("Pilot", body: .suv))
        XCTAssertEqual(d.stack, [.vehicleKind, .vehicleMake, .vehicleModel, .vehicleYear])
        d.vehicle.year = 2019
        XCTAssertEqual(d.said(names: [:]).map(\.words), ["Car", "Honda", "Pilot", "2019"])
        XCTAssertEqual(d.thingName, "The Pilot")
        // Back to the make by its chip; a new make forgets the model and the year.
        d.go(to: .vehicleMake)
        XCTAssertEqual(d.current, .vehicleMake)
        d.chooseMake("Honda")
        XCTAssertEqual(d.vehicle.model, "Pilot", "the same make keeps its model")
        d.go(to: .vehicleMake)
        d.chooseMake("Toyota")
        XCTAssertNil(d.vehicle.model)
        XCTAssertNil(d.vehicle.year)
        XCTAssertEqual(d.vehicle.drawing, .suv, "a car with no model is drawn as the kind")
        // Don't know: enough to add as it is.
        XCTAssertTrue(d.chooseModel(nil, body: nil))
        XCTAssertTrue(d.chooseMake(nil))
        XCTAssertEqual(d.thingName, "The car")
        // A bicycle's make is the last question; Other's words are trimmed, and blank is Don't know.
        d.go(to: .vehicleKind)
        d.chooseKind("bicycle")
        XCTAssertTrue(d.chooseMake("  Brompton "))
        XCTAssertEqual(d.vehicle.make, "Brompton")
        XCTAssertEqual(d.thingName, "The Brompton")
    }

    func testACarIsOneChangeWithEverythingSaidOnAdded() throws {
        var v = VehicleDraft(kind: "car", make: "Honda", model: "Pilot", body: .suv, year: 2019)
        v.nickname = "Grandpa's truck"
        v.plate = " 7klm204 "
        v.registrationMonth = 3
        v.registrationYear = 2027
        let new = try XCTUnwrap(VehicleSaving.add(v))
        XCTAssertEqual(new.name, "Grandpa's truck")
        XCTAssertEqual(new.picture, "body-suv")
        let json = try XCTUnwrap(JSONSerialization.jsonObject(with: CoreJSON.encoder.encode(new)) as? [String: Any])
        let fields = try XCTUnwrap(json["fields"] as? [String: Any])
        XCTAssertEqual(fields["make"] as? String, "Honda")
        XCTAssertEqual(fields["year"] as? Int, 2019)
        XCTAssertEqual(fields["plate"] as? String, "7KLM204")
        XCTAssertEqual(fields["registration_expires"] as? String, "2027-03", "the core sets the renewal from it, in the same change")
        XCTAssertNil(fields["vin"])
        v.nickname = nil
        let line = VehicleSaving.registrationLine(v, due: try XCTUnwrap(Day("2027-03-17")))
        XCTAssertEqual(line.title, "Renew the Pilot's registration")
        XCTAssertEqual(line.line, "A to-do on March 17, 2027, two weeks before it runs out.")
        v.registrationMonth = 2
        v.registrationYear = 2028
        XCTAssertEqual(VehicleSaving.expiry(v), PartialDate("2028-02"))
    }

    func testTheRegistrationsMonthIsNeverPastAndCanBeCleared() {
        var d = AddDraft(root: .vehicleKind)
        let march = RegistrationPlan.Month(month: 3, firstYear: 2027)
        let december = RegistrationPlan.Month(month: 12, firstYear: 2026)
        let plan = RegistrationPlan(due: nil, years: [2026, 2027, 2028, 2029], months: [march, december])
        d.registration(month: december)
        XCTAssertEqual(d.vehicle.registrationYear, 2026)
        d.clearRegistration()
        d.registration(month: march)
        XCTAssertEqual(d.vehicle.registrationYear, 2027, "March has gone this year")
        d.registration(month: december)
        XCTAssertEqual(d.vehicle.registrationYear, 2027, "a year chosen stays while the month fits it")
        d.registration(month: december)
        XCTAssertNil(d.vehicle.registrationMonth, "the month chosen again clears it")
        XCTAssertNil(d.vehicle.registrationYear)
        d.registration(month: march)
        d.registration(year: 2026, in: plan)
        XCTAssertNil(d.vehicle.registrationMonth, "March 2026 has gone: the month is let go")
        XCTAssertNil(VehicleSaving.expiry(d.vehicle))
    }

    @MainActor
    func testReviewIsOnlySavedOnceOnExplicitSave() async throws {
        let runner = CapturingRunner()
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let model = AddModel(start: .vehicle)
        model.draft.chooseKind("car")
        model.draft.chooseMake("Honda")
        model.draft.chooseModel("Pilot", body: .suv)
        model.draft.vehicle.year = 2019
        model.reviewVehicle()
        XCTAssertEqual(model.draft.current, .vehicleMore)
        XCTAssertFalse(runner.names.contains("add_entity"), "nothing is saved before Added has had its say")
        model.draft.vehicle.plate = "7KLM204"
        model.draft.registration(month: .init(month: 3, firstYear: 2027))
        XCTAssertFalse(runner.names.contains("add_entity"))
        await model.finishVehicle(store: store, router: Router())
        let adds = runner.commands.filter { $0["do"] as? String == "add_entity" }
        XCTAssertEqual(adds.count, 1, "one change")
        let fields = (adds.first?["entity"] as? [String: Any])?["fields"] as? [String: Any]
        XCTAssertEqual(fields?["plate"] as? String, "7KLM204")
        XCTAssertEqual(fields?["registration_expires"] as? String, "2027-03")
        XCTAssertFalse(runner.names.contains("add_todo"), "the renewal comes with the car, not as a second change")
        // Nothing is saved twice when Done follows.
        await model.finishVehicle(store: store, router: Router())
        XCTAssertEqual(runner.commands.filter { $0["do"] as? String == "add_entity" }.count, 1)
    }

    func testAVINIsCheckedAndGivesItsMakerAndYear() {
        XCTAssertTrue(VIN.checks("1HGCM82633A004352"))
        XCTAssertFalse(VIN.checks("1HGCM82634A004352"), "one character misread")
        XCTAssertNil(VIN.normalized("1HGCM82633A00435"), "sixteen")
        XCTAssertNil(VIN.normalized("1HGCM82633A0O4352"), "an O is never in a VIN")
        XCTAssertEqual(VIN.normalized("1hgcm8 2633a004352"), "1HGCM82633A004352")
        XCTAssertEqual(VIN.year("1HGCM82633A004352", thisYear: 2026), 2003)
        XCTAssertEqual(VIN.year("5FNYF6H59KB047312", thisYear: 2026), 2019)
        XCTAssertEqual(VIN.found(in: "MFD BY HONDA 05/19 VIN 5FNYF6H59KB047312 TYPE MPV"), ["5FNYF6H59KB047312"])
        XCTAssertEqual(VIN.found(in: "VIN 5FNYF6H5 9KB047312"), ["5FNYF6H59KB047312"], "printed in two parts")
        XCTAssertEqual(VIN.found(in: "VIN 5FNYF6H58KB047312"), [], "a check digit that doesn't match isn't offered")
        let lists = VehicleLists.bundled
        XCTAssertEqual(VIN.make("5FNYF6H59KB047312", lists: lists), "Honda")
        XCTAssertEqual(VINWords.found("5FNYF6H59KB047312", thisYear: 2026, lists: lists), "2019 Honda")
        var d = AddDraft(root: .vehicleKind)
        d.useVIN("5FNYF6H59KB047312", make: "Honda", year: 2019)
        XCTAssertEqual(d.stack, [.vehicleKind, .vehicleModel])
        XCTAssertTrue(d.vehicle.fromVIN)
        d.chooseModel("Pilot", body: .suv)
        XCTAssertEqual(d.vehicle.year, 2019, "the VIN's year stays when the model is picked")
        XCTAssertEqual(VehicleSaving.add(d.vehicle).map { _ in d.vehicle.vin }, "5FNYF6H59KB047312")
    }

    func testTheListsAreBundledAndAModelsYearsAreItsOwn() throws {
        let lists = VehicleLists.bundled
        XCTAssertGreaterThan(lists.version, 0, "lists/vehicles.json is in the app")
        XCTAssertEqual(lists.gridMakes("car").count, 20)
        let pilot = try XCTUnwrap(lists.model("car", make: "Honda", name: "pilot"))
        XCTAssertEqual(pilot.body, .suv)
        let years = pilot.years(thisYear: 2026)
        XCTAssertEqual(years.first, min(pilot.last, 2027))
        XCTAssertEqual(years.last, pilot.first)
        XCTAssertEqual(VehicleModel(name: "Fit", body: .hatchback, years: [[2007, 2020]]).line(thisYear: 2026), "Hatchback, until 2020")
        // The wheel never offers a year the model wasn't sold in the US.
        let ranger = try XCTUnwrap(lists.model("car", make: "Ford", name: "Ranger"))
        XCTAssertFalse(ranger.years(thisYear: 2026).contains(2015))
        XCTAssertTrue(ranger.years(thisYear: 2026).contains(2011) && ranger.years(thisYear: 2026).contains(2019))
        XCTAssertEqual(lists.models("motorcycle", make: "Honda").first?.body, .motorcycle)
    }

    func testTheDrawingsPathsRead() {
        let p = SVGPath.path("M6 46V37q0-3.5 4-4l18-2 13-10.5q2-1.7 5-1.7h24Z")
        XCTAssertFalse(p.isEmpty)
        let b = p.boundingRect
        XCTAssertEqual(b.minX, 6, accuracy: 0.01)
        XCTAssertEqual(b.maxY, 46, accuracy: 0.01)
        XCTAssertEqual(b.minY, 18.8, accuracy: 0.01)
        XCTAssertEqual(SVGPath.path("M10 10h5v5h-5Z").boundingRect, CGRect(x: 10, y: 10, width: 5, height: 5))
        XCTAssertEqual(BodyStyle(picture: "body-pickup"), .pickup)
        XCTAssertNil(BodyStyle(picture: "animal-03"))
    }
}

final class AddApplianceTests: XCTestCase {
    private let today = Day(year: 2026, month: 11, day: 25)!

    @MainActor
    func testFailedAddKeepsTheDraftAndUsesOneTokenOnRetry() async throws {
        let runner = CapturingRunner(failFirstAdd: true)
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let model = AddModel(start: .search)
        model.draft.start(.appliance(kind: "fridge", brand: nil), subject: nil, direct: true)
        model.original = model.draft
        model.draft.appliance.name = "Garage fridge"
        model.draft.appliance.waterFilter = true
        model.draft.appliance.waterFilterModel = "001A"
        await model.planner.load(ApplianceInput.current(model.draft, in: store), in: store)
        XCTAssertTrue(model.planner.ready(model.draft, in: store))
        let draft = model.draft
        await model.save(store: store, router: Router())
        XCTAssertFalse(model.finished)
        XCTAssertNotNil(model.failure)
        XCTAssertTrue(model.changed)
        XCTAssertEqual(model.draft, draft)
        await model.save(store: store, router: Router())
        XCTAssertTrue(model.finished)
        XCTAssertNil(model.failure)
        await model.save(store: store, router: Router())
        let attempts = runner.commands.filter { $0["do"] as? String == "add_entity" }
        XCTAssertEqual(attempts.count, 2)
        XCTAssertEqual(attempts.compactMap { $0["id"] as? String }, [model.saveToken, model.saveToken])
        XCTAssertEqual(runner.names.filter { $0 == "plan_appliance" }.count, 1)
        XCTAssertNotEqual(model.saveToken, AddModel(start: .search).saveToken)
    }

    @MainActor
    func testCorrectingAnUnconfirmedAdditionUsesANewRequest() async throws {
        let runner = CapturingRunner(failFirstAdd: true)
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let model = AddModel(start: .search)
        model.draft.start(.appliance(kind: "fridge", brand: nil), subject: nil, direct: true)
        model.original = model.draft
        model.draft.appliance.name = "Garage fridge"
        await model.planner.load(ApplianceInput.current(model.draft, in: store), in: store)
        await model.save(store: store, router: Router())
        XCTAssertFalse(model.finished)
        XCTAssertEqual(runner.names.filter { $0 == "add_entity" }.count, 1)
        model.draft.appliance.name = "Rivera fridge"
        XCTAssertFalse(model.planner.ready(model.draft, in: store))
        await model.save(store: store, router: Router())
        XCTAssertFalse(model.finished)
        XCTAssertEqual(runner.names.filter { $0 == "add_entity" }.count, 1)
        await model.planner.load(ApplianceInput.current(model.draft, in: store), in: store)
        await model.save(store: store, router: Router())
        XCTAssertTrue(model.finished)
        let attempts = runner.commands.filter { $0["do"] as? String == "add_entity" }
        guard attempts.count == 2 else { return XCTFail("Expected both submissions") }
        let ids = try attempts.map { try XCTUnwrap($0["id"] as? String) }
        XCTAssertNotEqual(ids[0], ids[1])
        let names = attempts.compactMap { ($0["entity"] as? [String: Any])?["name"] as? String }
        XCTAssertEqual(names, ["Garage fridge", "Rivera fridge"])
    }

    func testDirectEntryComparesAnswersAndSkipsUnnecessarySteps() throws {
        var draft = AddDraft(root: .search)
        draft.start(.appliance(kind: "furnace", brand: nil), subject: nil, direct: true)
        let initial = draft
        draft.push(.applianceReview)
        XCTAssertFalse(draft.hasChanges(from: initial))
        XCTAssertFalse(draft.showsSaveNow(on: .applianceReview))
        draft.appliance.location = "Garage"
        let (unit, room) = try XCTUnwrap(ApplianceSaving.fields(draft.appliance, today: today))
        XCTAssertEqual(unit.name, "The furnace")
        XCTAssertTrue(room.todos.isEmpty)
        XCTAssertTrue(room.details.isEmpty)
        draft.push(.applianceRemind)
        XCTAssertTrue(draft.showsSaveNow(on: .applianceRemind))
        draft.appliance.filterSize = " 016 × 20 × 1 in "
        draft.appliance.filterLocation = " Behind return grille "
        draft.appliance.name = " Upstairs furnace "
        draft.push(.applianceReview)
        XCTAssertEqual(draft.path, [.applianceReview])
        XCTAssertTrue(draft.hasChanges(from: initial))
        let (renamed, parts) = try XCTUnwrap(ApplianceSaving.fields(draft.appliance, today: today))
        XCTAssertEqual(renamed.name, "Upstairs furnace")
        XCTAssertEqual(parts.details["filter_location"], .text("Behind return grille"))
        XCTAssertEqual(parts.details["filter_size"], .text("016 × 20 × 1 in"))
        XCTAssertTrue(parts.todos.isEmpty)
        draft.chooseApplianceKind("fridge")
        XCTAssertNil(draft.appliance.filterLocation)
        XCTAssertNil(draft.appliance.name)
        draft.appliance.waterFilter = true
        draft.appliance.waterFilterModel = "007A"
        draft.appliance.filterLocation = "Top shelf"
        let (_, water) = try XCTUnwrap(ApplianceSaving.fields(draft.appliance, today: today))
        XCTAssertEqual(water.details["water_filter_location"], .text("Top shelf"))
        XCTAssertEqual(water.details["water_filter_model"], .text("007A"))
        XCTAssertNil(water.details["filter_location"])
        XCTAssertTrue(water.todos.isEmpty)
        draft.appliance.waterFilter = nil
        XCTAssertNil(draft.appliance.filterLocation)
        XCTAssertNil(draft.appliance.waterFilterModel)
    }

    func testStepsAndChipsForAFurnace() {
        var d = AddDraft(root: .applianceKind)
        XCTAssertFalse(d.canSave)
        d.chooseApplianceKind("furnace")
        XCTAssertEqual(d.current, .applianceBrand)
        XCTAssertEqual(d.thingName, "The furnace")
        XCTAssertTrue(d.canSave, "a furnace's kind names it")
        XCTAssertTrue(d.showsSaveNow(on: .applianceBrand))
        d.chooseBrand("Carrier")
        d.chooseAge(.fiveToTen)
        XCTAssertEqual(d.current, .applianceRemind, "a furnace asks about its filter")
        d.appliance.filterSize = "16 × 25 × 1"
        XCTAssertEqual(d.said(names: [:]).map(\.words), ["Furnace", "Carrier", "5 to 10 years", "Filter 16 × 25 × 1"])
        d.go(to: .applianceBrand)
        d.chooseBrand("")
        XCTAssertEqual(Array(d.said(names: [:]).map(\.words).prefix(2)), ["Furnace", "Brand not known"])
        XCTAssertEqual(d.appliance.age, .fiveToTen, "going back keeps what was said after")
        d.go(to: .applianceKind)
        d.chooseApplianceKind("dishwasher")
        XCTAssertEqual(d.appliance.brand, "", "Don't know about the brand stays with another kind")
        d.chooseBrand("Bosch")
        d.chooseAge(.dontKnow)
        XCTAssertEqual(d.current, .applianceReview, "a dishwasher has no reminder to ask about")
    }

    func testSomethingElseNeedsItsName() {
        var d = AddDraft(root: .applianceKind)
        d.chooseApplianceKind("other")
        XCTAssertEqual(d.current, .applianceKind, "no name yet: nothing happens")
        d.appliance.name = "  The sump pump "
        d.chooseApplianceKind("other")
        XCTAssertEqual(d.current, .applianceBrand)
        XCTAssertEqual(d.thingName, "The sump pump")
        XCTAssertEqual(BrandLists.bundled.brands("other"), [])
    }

    func testChoosingAFilterDoesNotOptIntoAReminder() throws {
        for (kind, brand) in [("furnace", "Carrier"), ("fridge", "LG")] {
            var draft = AddDraft(root: .search)
            draft.start(.appliance(kind: kind, brand: nil), direct: true)
            draft.chooseBrand(brand)
            draft.chooseAge(.underFive)
            XCTAssertEqual(draft.current, .applianceRemind)
            if kind == "furnace" {
                XCTAssertTrue(ApplianceKinds.filterSizes.contains("16 × 25 × 1"))
                draft.appliance.filterSize = "16 × 25 × 1"
            } else {
                draft.appliance.waterFilter = true
            }
            XCTAssertFalse(draft.appliance.remindAboutFilter)
            XCTAssertEqual(ApplianceSaving.choices(draft.appliance, today: today), ApplianceChoices(today: today))
            let (_, extra) = try XCTUnwrap(ApplianceSaving.fields(draft.appliance, today: today))
            if kind == "furnace" {
                XCTAssertEqual(extra.details["filter_size"], .text("16 × 25 × 1"))
            } else {
                XCTAssertEqual(extra.details["has_water_filter"], .bool(true))
                XCTAssertNil(extra.details["water_filter_model"])
            }
            XCTAssertTrue(extra.todos.isEmpty)
        }
    }

    func testFilterChoicesKeepEveryIntervalAndDoNotCalculateTheDate() throws {
        let day = try XCTUnwrap(Day("2028-01-31"))
        var draft = ApplianceDraft(kind: "furnace")
        for interval in 1...12 {
            draft.filterMonths = interval
            for answer in HowLongAgo.months {
                draft.filterChange = answer
                let choices = ApplianceSaving.choices(draft, today: day)
                XCTAssertEqual(choices, ApplianceChoices(today: day, last: answer, filterMonths: interval))
            }
        }
        let review = try exampleAppliance(draft, today: day, [(.airFilter, "2028-02-29", "P2M")])
        XCTAssertTrue(review.lines.first?.line.contains("Every 2 months, first on February 29, 2028") == true)
        draft.filterMonths = 3
        XCTAssertNil(review.addition(draft, today: day, id: "furnace"))
    }

    func testTheFilterAndBatteryRemindersAndWhatTheCoreReceives() throws {
        var a = ApplianceDraft(kind: "furnace", brand: "Carrier", age: .fiveToTen)
        a.filterLast = .oneToThree
        a.filterSize = "16 × 25 × 1"
        a.location = "Basement"
        let review = try exampleAppliance(a, today: today, [(.airFilter, "2026-12-25", "P3M")])
        let r = review.lines
        XCTAssertEqual(r.map(\.title), ["Change the furnace's filter"])
        XCTAssertEqual(r.first?.line, "Every 3 months, first on December 25, 2026, with a 16 × 25 × 1 filter to buy.")
        let (new, with) = try XCTUnwrap(review.addition(a, today: today, id: "furnace"))
        XCTAssertEqual(new.name, "The furnace")
        let json = try XCTUnwrap(JSONSerialization.jsonObject(with: CoreJSON.encoder.encode(with)) as? [String: Any])
        let details = try XCTUnwrap(json["details"] as? [String: Any])
        XCTAssertEqual(details["installed_between"] as? String, "2016/2021")
        XCTAssertEqual(details["filter_size"] as? String, "16 × 25 × 1")
        let todos = try XCTUnwrap(json["todos"] as? [[String: Any]])
        let timing = try XCTUnwrap(todos.first?["timing"] as? [String: Any])
        XCTAssertEqual(timing["every"] as? String, "P3M")
        XCTAssertEqual(timing["first_due"] as? String, "2026-12-25")
        XCTAssertNil(todos.first?["last_done"], "a time said roughly is never a made-up tick")
        let entity = try XCTUnwrap(JSONSerialization.jsonObject(with: CoreJSON.encoder.encode(new)) as? [String: Any])
        XCTAssertEqual((entity["fields"] as? [String: Any])?["location"] as? String, "basement")

        var smoke = ApplianceDraft(kind: "smoke_alarm", count: 6, batteryType: "9-volt")
        XCTAssertNil(ApplianceSaving.choices(smoke, today: today).last)
        smoke.remindAboutBatteries = true
        XCTAssertEqual(ApplianceSaving.choices(smoke, today: today).last, .dontKnow)
        smoke.batteriesLast = .lastYear
        smoke.remindAboutTests = true
        let both = try exampleAppliance(smoke, today: today, [(.batteries, "2026-12-02", "P1Y"), (.alarmTest, "2026-12-02", "P1M")])
        XCTAssertEqual(both.input.choices.last, .lastYear)
        XCTAssertTrue(both.input.choices.monthlyTests)
        XCTAssertEqual(both.lines.map(\.title), ["Change the smoke alarm batteries", "Test the smoke alarms"])
        XCTAssertEqual(both.lines.first?.line, "Once a year, first on December 2, 2026: 6 9-volt batteries.")
        smoke.batteryType = "sealed"
        XCTAssertNil(both.addition(smoke, today: today, id: "alarms"))
        let sealed = try exampleAppliance(smoke, today: today, [(.alarmTest, "2026-12-02", "P1M")])
        XCTAssertNil(sealed.input.choices.last)
        XCTAssertTrue(sealed.input.choices.monthlyTests)
        XCTAssertEqual(sealed.lines.map(\.title), ["Test the smoke alarms"])
        let (_, sw) = try XCTUnwrap(sealed.addition(smoke, today: today, id: "alarms"))
        XCTAssertEqual(sw.details["alarm_count"], .number(6))
        XCTAssertNil(ApplianceSaving.choices(ApplianceDraft(kind: "oven"), today: today).last)
        XCTAssertNil(ApplianceSaving.choices(ApplianceDraft(kind: "furnace"), today: today).last)
    }

    func testSealedAlarmsNeverSelectATestReminderOrKeepTheBatteryReminder() throws {
        var alarms = ApplianceDraft(kind: "smoke_alarm", count: 6, batteriesLast: .lastYear, batteryType: "9-volt")
        XCTAssertTrue(alarms.remindAboutBatteries)
        XCTAssertFalse(alarms.remindAboutTests)
        alarms.batteryType = "sealed"
        XCTAssertFalse(alarms.remindAboutBatteries)
        XCTAssertEqual(ApplianceSaving.choices(alarms, today: today), ApplianceChoices(today: today))
        alarms.remindAboutTests = true
        alarms.batteryType = "AA"
        XCTAssertFalse(alarms.remindAboutBatteries)
        XCTAssertTrue(alarms.remindAboutTests)
        XCTAssertEqual(ApplianceSaving.choices(alarms, today: today), ApplianceChoices(today: today, monthlyTests: true))
        let (_, saved) = try XCTUnwrap(ApplianceSaving.fields(alarms, today: today))
        XCTAssertEqual(saved.details, ["alarm_count": .number(6), "battery_type": .text("AA")])
    }

    func testTanklessHeaterDropsTheTankFlushAnswer() throws {
        var heater = ApplianceDraft(kind: "water_heater", fuel: "gas", flushedLast: .never, waterHeaterType: "tank")
        XCTAssertTrue(heater.remindAboutFlush)
        XCTAssertEqual(ApplianceSaving.choices(heater, today: today).last, .never)
        heater.waterHeaterType = "tankless"
        XCTAssertNil(ApplianceSaving.choices(heater, today: today).last)
        heater.waterHeaterType = "tank"
        XCTAssertFalse(heater.remindAboutFlush)
        heater.remindAboutFlush = true
        XCTAssertEqual(ApplianceSaving.choices(heater, today: today).last, .dontKnow)
        heater.waterHeaterType = nil
        XCTAssertFalse(heater.remindAboutFlush)
        XCTAssertNil(ApplianceSaving.choices(heater, today: today).last)
        let (_, saved) = try XCTUnwrap(ApplianceSaving.fields(heater, today: today))
        XCTAssertEqual(saved.details, ["fuel": .text("gas")])
    }

    func testChangingEquipmentTypeDropsOnlyInapplicableReminders() throws {
        let today = try XCTUnwrap(Day("2026-11-30"))
        var heater = ApplianceDraft(kind: "water_heater", fuelOther: "Pellets")
        heater.waterHeaterType = "tank"
        XCTAssertNil(ApplianceSaving.choices(heater, today: today).last)
        heater.remindAboutFlush = true
        XCTAssertEqual(ApplianceSaving.choices(heater, today: today).last, .dontKnow)
        heater.remindAboutFlush = false
        XCTAssertNil(ApplianceSaving.choices(heater, today: today).last)
        heater.remindAboutFlush = true
        heater.flushedLast = .thisYear
        XCTAssertEqual(ApplianceSaving.choices(heater, today: today).last, .thisYear)
        heater.waterHeaterType = "tankless"
        let (_, saved) = try XCTUnwrap(ApplianceSaving.fields(heater, today: today))
        XCTAssertNil(heater.flushedLast)
        XCTAssertNil(ApplianceSaving.choices(heater, today: today).last)
        XCTAssertEqual(saved.details["water_heater_type"], .text("tankless"))
        XCTAssertEqual(saved.details["free:Other fuel"], .text("Pellets"))
        let dryer = ApplianceDraft(kind: "dryer", dryerVenting: "ventless")
        XCTAssertEqual(ApplianceSaving.fields(dryer, today: today)?.1.details["dryer_venting"], .text("ventless"))
    }

    func testAgesAreRangesNeverAYear() {
        XCTAssertEqual(ApplianceAge.underFive.installedBetween(thisYear: 2026), "2021/")
        XCTAssertEqual(ApplianceAge.overTen.installedBetween(thisYear: 2026), "/2016")
        XCTAssertNil(ApplianceAge.dontKnow.installedBetween(thisYear: 2026))
        XCTAssertEqual(ApplianceAge.words("2016/2021"), "Between 2016 and 2021")
        XCTAssertEqual(ApplianceAge.words("2021/"), "2021 or later")
        XCTAssertEqual(ApplianceAge.words("/2016"), "Before 2016")
        XCTAssertNil(ApplianceAge.words("2016"))
    }

    @MainActor
    func testTheLabelIsReadOnThePhone() async {
        let lines = await LabelReading.lines(AddDebug.label())
        XCTAssertTrue(lines.contains { LabelReading.value($0).replacingOccurrences(of: " ", with: "") == "59SC5A080S17--14" }, "\(lines)")
        XCTAssertEqual(lines.first.map { $0.uppercased().hasPrefix("CARRIER") }, true, "top to bottom: \(lines)")
    }

    func testTheLabelsLinesAreThePersonsToPick() {
        XCTAssertEqual(LabelReading.value("MODEL 59SC5A080S17--14"), "59SC5A080S17--14")
        XCTAssertEqual(LabelReading.value("Serial No: 2419A61234"), "2419A61234")
        XCTAssertEqual(LabelReading.value("INPUT 80,000 BTU/HR"), "INPUT 80,000 BTU/HR", "a line that isn't named is kept whole")
        var d = AddDraft(root: .applianceKind)
        d.chooseApplianceKind("furnace")
        d.chooseBrand("Carrier")
        d.push(.applianceLabel)
        d.labelDone()
        XCTAssertEqual(d.current, .applianceRemind, "a photo taken at the age step goes on from there")
        XCTAssertEqual(ApplianceWords.addButton(ApplianceDraft(kind: "smoke_alarm")), "Add the smoke alarms")
    }
}

/// Records every command (as JSON) and answers as the preview does.
final class CapturingRunner: CoreRunner, @unchecked Sendable {
    var folder: URL? { nil }
    private let inner = PreviewRunner()
    private let lock = NSLock()
    private var failFirstAdd: Bool
    init(failFirstAdd: Bool = false) { self.failFirstAdd = failFirstAdd }
    private(set) var commands: [[String: Any]] = []
    var names: [String] { lock.withLock { commands.compactMap { $0["do"] as? String } } }

    func run(_ json: Data) async -> Data {
        if let c = try? JSONSerialization.jsonObject(with: json) as? [String: Any] {
            let fail = lock.withLock {
                commands.append(c)
                guard failFirstAdd, c["do"] as? String == "add_entity" else { return false }
                failFirstAdd = false
                return true
            }
            if fail { return Data() }
        }
        return await inner.run(json)
    }
}

/// A business search that counts what it's asked, as Apple's would be.
final class CountingSearch: BusinessSearching, @unchecked Sendable {
    private let lock = NSLock()
    private var asked: [String] = []
    var words: [String] { lock.withLock { asked } }
    func search(_ words: String) async throws -> [FoundBusiness] {
        lock.withLock { asked.append(words) }
        return [FoundBusiness(id: 0, name: "Plumb House", address: "14 Example Lane", phone: "", website: "", latitude: 42, longitude: -71)]
    }
}

final class AddMapsTests: XCTestCase {
    @MainActor
    func testNothingGoesToAppleUntilSearchIsTapped() async {
        let search = CountingSearch()
        let model = BusinessSearchModel(words: "plumber", searching: search)
        XCTAssertEqual(search.words, [], "opening with the kind's word sends nothing")
        model.query = "plumb"
        model.query = "plumbe"
        try? await Task.sleep(for: .milliseconds(600))
        XCTAssertEqual(search.words, [], "typing sends nothing")
        await model.search()
        XCTAssertEqual(search.words, ["plumbe"], "Search sends the words as they stand, once")
        XCTAssertEqual(model.results.map(\.name), ["Plumb House"])
        model.query = "  "
        await model.search()
        XCTAssertEqual(search.words.count, 1, "blank words aren't sent")
    }
}

final class AddDuplicateTests: XCTestCase {
    func testTheSameKindAndNameIsSaidToBeAlreadyHere() {
        let furnace = EntitySummary(id: "f1", name: "The furnace", picture: nil, kind: "furnace", kindLabel: nil, entityType: .appliance)
        let paws = EntitySummary(id: "p1", name: "Paws & Claws", picture: nil, kind: "vet", kindLabel: nil, entityType: .provider)
        var lists = HomeLists.empty
        lists.appliances = [furnace]
        lists.providers = [paws]
        var d = AddDraft(root: .applianceKind)
        d.chooseApplianceKind("furnace")
        XCTAssertEqual(AddDuplicates.find(d, lists: lists)?.id, "f1")
        d.go(to: .applianceKind)
        d.chooseApplianceKind("fridge")
        XCTAssertNil(AddDuplicates.find(d, lists: lists), "another kind isn't a duplicate")
        var h = AddDraft(root: .helperDoes)
        h.chooseDoes("vet")
        h.typed("Paws and Claws")
        XCTAssertEqual(AddDuplicates.find(h, lists: lists)?.id, "p1")
        h.chooseExisting("p1", name: "Paws & Claws")
        XCTAssertNil(AddDuplicates.find(h, lists: lists), "picked as the one already here, it isn't a second")
    }

    func testAnotherKindKeepsWhatFitsAnyKind() {
        var d = AddDraft(root: .applianceKind)
        d.chooseApplianceKind("furnace")
        d.chooseBrand("Carrier")
        d.chooseAge(.fiveToTen)
        d.appliance.filterSize = "16 × 25 × 1"
        d.appliance.location = "Basement"
        d.go(to: .applianceKind)
        XCTAssertEqual(d.said(names: [:]).map(\.words), ["Furnace", "Carrier", "5 to 10 years", "Filter 16 × 25 × 1", "Basement"], "going back keeps the rest in view")
        d.chooseApplianceKind("air_conditioner")
        XCTAssertEqual(d.appliance.brand, "Carrier", "Carrier makes both")
        XCTAssertEqual(d.appliance.location, "Basement")
        d.go(to: .applianceKind)
        d.chooseApplianceKind("dishwasher")
        XCTAssertNil(d.appliance.brand, "a furnace brand that doesn't make dishwashers is let go, chip and all")
        XCTAssertNil(d.appliance.filterSize)
        XCTAssertEqual(d.appliance.age, .fiveToTen)
    }
}
