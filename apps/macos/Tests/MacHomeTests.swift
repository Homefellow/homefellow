import AppKit
import XCTest
@testable import Homefellow

// Home on a Mac (Screens/MacHomeView.swift, MacEntityPage.swift, MacHomeSheets.swift, MacAddSheet.swift and
// App/MacHomeShared.swift): the words and rules are the iPhone's own, compiled from apps/ios, so these hold the
// places the Mac joins them: rows' second lines, search, a page's details and who set them, adding with its
// duplicate check, who-for and reminders, Home's questions, the face tray, and the notes' Undo.

private func summary(_ id: String, _ name: String, type: EntityType, kind: String? = nil, label: String? = nil) -> EntitySummary {
    var e = EntitySummary(id: id, name: name, picture: nil, kind: kind, kindLabel: label)
    e.entityType = type
    return e
}

private func page(_ type: EntityType, name: String = "Biscuit", columns: [ShownDetail] = [], typed: [ShownDetail] = [], left: Left? = nil) -> EntityPage {
    EntityPage(id: "e1", entityType: type, name: name, picture: nil, left: left, columns: columns, typed: typed, typedUnfilled: [], free: [],
               otherNames: [], providers: [], looksAfter: [], notes: [], todos: [], events: [])
}

private func detail(_ id: String, _ value: CoreValue, kind: String? = nil, label: String? = nil) -> ShownDetail {
    ShownDetail(id: id, label: id.capitalized, value: value, valueLabel: label, valueKind: kind)
}

private let today = Day("2026-11-30")!

final class MacHomeTests: XCTestCase {
    func testPageEditEncodesChangedFieldsTogetherAndFailsClosed() throws {
        let edit = try HomeEditing.edit(revision: "opened", type: .appliance,
                                        changes: [("make", .text("GE")), ("water_filter_model", .clear), ("has_water_filter", .yesNo(false))],
                                        name: "Fridge", addNames: ["Kitchen"])
        let body = try XCTUnwrap(JSONSerialization.jsonObject(with: CoreJSON.encoder.encode(edit)) as? [String: Any])
        XCTAssertEqual(body["revision"] as? String, "opened")
        XCTAssertEqual(body["add_names"] as? [String], ["Kitchen"])
        XCTAssertNil(body["colour"])
        let details = try XCTUnwrap(body["details"] as? [String: Any])
        XCTAssertTrue(details["water_filter_model"] is NSNull)
        XCTAssertEqual(details["has_water_filter"] as? Bool, false)
        let change = try XCTUnwrap(body["change"] as? [String: Any])
        XCTAssertEqual(change["name"] as? String, "Fridge")
        XCTAssertNil(change["picture"])
        XCTAssertEqual((change["fields"] as? [String: Any])?["make"] as? String, "GE")
        XCTAssertThrowsError(try HomeEditing.edit(revision: "opened", type: .vehicle,
                                                  changes: [("make", .text("Honda")), ("year", .text("bad"))]))
    }

    func testApplianceChoicesKeepThePartSeparateFromItsRoom() throws {
        let day = try XCTUnwrap(Day("2028-01-31"))
        var draft = ApplianceDraft(kind: "furnace")
        draft.filterChange = .oneToThree
        let review = try exampleAppliance(draft, today: day, [(.airFilter, "2028-02-29", "P3M")])
        XCTAssertEqual(review.input.choices.last, .oneToThree)
        XCTAssertTrue(review.lines.first?.line.contains("February 29, 2028") == true)
        draft.filterChange = .threeToSix
        XCTAssertNil(review.addition(draft, today: day, id: "furnace"))
        XCTAssertEqual(ApplianceKinds.places(for: "fridge").first, "Kitchen")
        XCTAssertEqual(ApplianceKinds.filterPlaces("water_filter_location").first, "Inside the fridge")
        XCTAssertFalse(ApplianceKinds.filterPlaces("filter_location").contains("Inside the fridge"))
    }

    func testHouseholdEditorsUseFieldChoicesAndAllowFutureRenewals() {
        let options = [Choice(id: "gas", label: "Gas"), Choice(id: "electric", label: "Electric")]
        let fuel = ShownDetail(id: "fuel", label: "Fuel", value: .text("gas"), valueLabel: "Gas", valueKind: "choice", choices: options)
        XCTAssertEqual(HomeDetails.choices(for: fuel, type: .appliance).map(\.id), ["gas", "electric"])
        let coverage = ShownDetail(id: "coverage_type", label: "Coverage", value: .null, valueLabel: nil,
                                   valueKind: "choice", choices: [Choice(id: "health_insurance", label: "Health")])
        XCTAssertEqual(HomeDetails.choices(for: coverage, type: .provider).map(\.id), ["health_insurance"])
        let day = Day("2026-12-17")!
        XCTAssertTrue(HomeDetails.partialYears(for: "policy_renews", today: day).contains(2027))
        XCTAssertFalse(HomeDetails.partialYears(for: "installed", today: day).contains(2027))
        XCTAssertTrue(HomeDetails.partialYears(for: "policy_renews", today: day, selected: 2040).contains(2040))
        var field = HomeDetailValue.clear
        XCTAssertNil(field.answer)
        field.answer = false
        XCTAssertEqual(field, .yesNo(false))
        field.answer = nil
        XCTAssertEqual(field, .clear)
    }

    func testHouseholdCardAndPageUseTheActualSavedFacts() {
        let car = summary("car", "Bluebird", type: .vehicle, kind: "car")
        let shop = summary("shop", "Maple Garage", type: .provider, kind: "mechanic")
        XCTAssertEqual(HouseholdArea.vehicles.savedLabel([car, shop]), "1 car · 1 mechanic")
        let oven = page(.appliance, columns: [detail("kind", .text("oven")), detail("make", .text("Samsung")),
                                              detail("model", .null), detail("location", .null)])
        XCTAssertEqual(PageFacts.appliancePrompt(oven, featuring: [])?.detail.id, "model")
        var vehicle = page(.vehicle, columns: [detail("kind", .text("car"))],
                           typed: [detail("oil_change_every", .text("P90D"), kind: "length")])
        XCTAssertNil(PageFacts.oilInterval(vehicle))
        vehicle.service = ServiceHistory(options: [Choice(id: "oil_change", label: "Oil change")], records: [])
        XCTAssertEqual(PageFacts.oilInterval(vehicle).flatMap(HomeWords.value), "Every 90 days")
        XCTAssertFalse(PageFacts.groups(vehicle).flatMap(\.facts).contains { $0.value == "Every 90 days" })
    }

    func testProviderExtrasKeepTheirEditKeyAndMaskOlderNumbers() {
        let extras = [FreeDetail(name: "office_door", value: .text("East"), label: "Office door"),
                      FreeDetail(name: "member_id", value: .text("Rivera-test"), label: "Member ID", requiresUnlock: true)]
        let clinic = EntityPage(id: "vet", entityType: .provider, name: "Juniper Paws", picture: nil, left: nil,
                                columns: [], typed: [], typedUnfilled: [], free: extras, otherNames: [],
                                providers: [], looksAfter: [], notes: [], todos: [], events: [])
        let facts = PageFacts.groups(clinic).flatMap(\.facts)
        XCTAssertEqual(facts.map(\.value), ["East", "••••"])
        XCTAssertEqual(facts.map(\.label), ["Office door", "Member ID"])
        XCTAssertEqual(HomeDetails.saveFree(name: "Entrance", value: "East", previousName: "office_door"),
                       .free(name: "Entrance", value: "East", previousName: "office_door"))
    }

    func testInstallationCorrectionUsesOneSaveAndKeepsCustomKeys() {
        let oven = page(.appliance, name: "Oven", columns: [detail("installed", .text("2022"), kind: "day_optional")],
                        typed: [detail("installed_between", .text("2021/"))])
        XCTAssertEqual(PageSummary.installedLine(oven), "Put in 2022.")
        XCTAssertEqual(HomeDetails.known(oven).map(\.id), ["installed"])
        XCTAssertEqual(HomeDetails.freeKey(original: "breaker_number", label: "Breaker number", edited: "Breaker number"), "breaker_number")
        let changed = HomeEditing.changed(start: [:], now: ["installed_between": .text("2021/"), "installed": .partial(PartialDate("2022")!)],
                                          order: ["installed", "installed_between"])
        XCTAssertEqual(changed.map(\.id), ["installed"])
    }

    func testCustomEquipmentStartsWithNameAndOnlySharesAnExplicitKitchen() {
        var draft = AddDraft(root: .search)
        draft.start(.appliance(kind: "other", brand: nil), direct: true)
        XCTAssertEqual(draft.current, .applianceReview)
        XCTAssertFalse(draft.canSave)
        draft.appliance.name = "Coffee maker"
        XCTAssertTrue(draft.canSave)
        var lists = HomeLists.empty
        var maker = summary("maker", "Coffee maker", type: .appliance, kind: "other")
        lists.appliances = [maker]
        XCTAssertEqual(lists.area(containing: maker.id, preferring: .kitchen), .systems)
        maker.location = "KITCHEN"
        lists.appliances = [maker]
        XCTAssertEqual(lists.area(containing: maker.id, preferring: .kitchen), .kitchen)
        XCTAssertEqual(HouseholdArea.kitchen.bookmarkArea(for: maker, in: lists), .systems)
        XCTAssertEqual(HouseholdArea.systems.records(in: lists), [maker])
    }

    func testCareProvidersAreRankedWithoutHidingOtherChoices() {
        let vet = summary("vet", "Paws", type: .provider, kind: "vet")
        let dentist = summary("dentist", "River Dental", type: .provider, kind: "dentist")
        XCTAssertEqual(PageLinks.providers([vet, dentist], for: .person), [dentist, vet])
        XCTAssertEqual(PageLinks.providers([dentist, vet], for: .animal), [vet, dentist])
        XCTAssertTrue(PageFacts.showLinks(page(.animal), thin: true))
        XCTAssertTrue(PageFacts.showLinks(page(.person), thin: true))
        XCTAssertEqual(PageLinks.addLabel(page(.person)), "Choose a provider")
    }

    func testVehicleFactsGroupRegistrationWithInspectionAcrossEditors() {
        let car = page(.vehicle, columns: [detail("make", .text("Honda")), detail("plate", .text("RIV"))],
                       typed: [detail("oil_grade", .text("0W-20")), detail("inspection_due", .text("2027-05-01"))])
        let sections = HomeDetails.sections(car.columns + car.typed, on: car)
        XCTAssertEqual(sections.map(\.id), [.details, .registration, .supplies])
        XCTAssertEqual(sections[1].fields.map(\.id), ["plate", "inspection_due"])
        XCTAssertEqual(PageFacts.groups(car).map(\.heading), sections.map(\.heading))
    }

    func testPolicySeparatesTheProtectedNumberFromContacts() {
        let company = detail("does", .text("insurer"))
        let type = detail("coverage_type", .text("car_insurance"), label: "Car insurance")
        let account = detail("account", .text("RIV-4471"))
        let policy = page(.provider, columns: [company, account, detail("phone", .null)],
                          typed: [type, detail("claims_phone", .text("555-0102")), detail("policy_renews", .text("2027-04"), kind: "day_optional")])
        let sections = PageFacts.providerSections(policy)
        XCTAssertEqual(sections.map(\.kind), [.policy, .contact])
        XCTAssertEqual(sections.flatMap(\.rows).map(\.id), ["coverage_type", "account", "policy_renews", "claims_phone"])
        XCTAssertEqual(HomeWords.value(account), "••••4471")
        XCTAssertEqual(HomeDetails.label(account, on: policy), "Policy or member number")
        XCTAssertNil(PageFacts.policyPrompt(policy))
        XCTAssertNil(PageFacts.missingPhone(policy))
        let sparse = page(.provider, columns: [company, detail("account", .null), detail("phone", .null)], typed: [type])
        XCTAssertEqual(PageFacts.policyPrompt(sparse)?.detail.id, "account")
        XCTAssertEqual(PageLinks.addLabel(sparse), "Link to policy")
    }

    func testVehicleYearAndServiceKeepTheirOwnSources() throws {
        let unit = page(.vehicle, name: "The Honda", columns: [
            detail("kind", .text("car")), detail("make", .text("Honda")),
            detail("model", .text("Pilot")), detail("year", .null, kind: "number")
        ])
        let year = try XCTUnwrap(PageFacts.nextCarField(unit))
        XCTAssertEqual(PageFacts.carPrompt(year), "Add year")
        XCTAssertEqual(HomeDetailControl.of(year), .year)
        XCTAssertTrue(PageFacts.lookupFirst(unit))
        let visit = ServiceRecord(id: "v", work: "inspection", on: PartialDate("2026"), odometer: nil, unit: nil, note: nil)
        let reading = ServiceRecord(id: "r", work: "brakes", on: nil, odometer: 51000, unit: "mi", note: nil)
        let history = ServiceHistory(options: [], records: [visit, reading])
        XCTAssertEqual(history.vehicleHighlights, [visit, reading])
        XCTAssertEqual(visit.summary, "2026")
        XCTAssertTrue(reading.summary.hasPrefix("Date unknown"))
        XCTAssertEqual(ServiceEdit(record: reading).form.unit, "mi")
    }

    func testFilterFactsBelongToOneColumnAndKeepTheRoom() {
        var furnace = page(.appliance, columns: [detail("location", .text("Basement"))],
                           typed: [detail("filter_size", .text("16 × 25 × 1")), detail("filter_location", .text("Hall closet"))])
        furnace.supplies = [HouseholdSupply(detail: "filter_size", label: "Air filter", locationDetail: "filter_location", work: "filter", item: "Air filter 16 × 25 × 1")]
        let supplies = PageFacts.supplies(on: furnace, editable: true)
        XCTAssertEqual(PageFacts.groups(furnace, featuring: supplies).flatMap(\.facts).map(\.value), ["Basement"])
        XCTAssertEqual(PageFacts.groups(furnace).flatMap(\.facts).count, 3)
        XCTAssertEqual(PageFacts.providerSections(page(.provider, columns: [detail("does", .text("electricity")), detail("email", .text("service@example.org"))],
                                               typed: [detail("outage_phone", .text("555-0101"))])).first?.rows.first?.id, "outage_phone")
    }

    func testLinkPickerUsesSavedFactsAndTreatsTheHouseholdAsOneChoice() {
        var lists = HomeLists.empty
        var unit = summary("u", "The furnace", type: .appliance, kind: "furnace", label: "Furnace")
        unit.location = "Attic"
        unit.make = "Trane"
        lists.appliances = [unit]
        XCTAssertEqual(ProviderCatalog.targets("heating_and_cooling", focus: nil, lists: lists), [unit])
        XCTAssertTrue(PageLinks.matches(unit, query: "attic trane"))
        XCTAssertFalse(PageLinks.matches(unit, query: "basement"))
        XCTAssertEqual(PageLinks.toggle("u", in: ["household"]), ["u"])
        XCTAssertEqual(unit.linkName, "Trane furnace (Attic)")
        lists.appliances.append(summary("v", "The furnace", type: .appliance, kind: "furnace"))
        let subject = lists.askSubject(id: "u", fallback: "the furnace")
        XCTAssertEqual(AskAbout.question(AskWording.pageQuestions[0], about: subject), "About Trane furnace (Attic): What details have we saved?")
        XCTAssertEqual(ApplianceKinds.places(for: "fridge").first, "Kitchen")
    }

    func testSavedLookupOrderAndLinkedSubjectSurviveAdd() {
        let unit = Found(id: "f", name: "Furnace", matched: "Air filter · 16x25x1", entityType: .appliance, kind: "furnace", gone: false, score: 94)
        let company = Found(id: "p", name: "River Mutual", matched: "Bluebird's insurer", entityType: .provider, kind: "insurer", gone: false, score: 85)
        let rows = AddSearch.results("HVAC filters", found: [unit, company])
        XCTAssertEqual(rows.prefix(3).map(\.action), [.open("f"), .open("p"), .airFilter])
        XCTAssertEqual(HomeSearch.line(company, kindLabel: "Car insurance"), "Bluebird's insurer")
        let key = HouseholdLookup.Request(query: "vet", revision: 1, retry: 0)
        XCTAssertNil(HouseholdLookup(request: key).current(.init(query: "vet", revision: 2, retry: 0)))
    }

    func testAreaSummaryAndFilterShortcutUseTheSelectedUnit() {
        var lists = HomeLists.empty
        XCTAssertFalse(HouseholdArea.systems.suggestions(in: lists).contains(.airFilter))
        lists.appliances = ["Attic", "Garage"].map { room in
            var row = summary(room, "The furnace", type: .appliance, kind: "furnace")
            row.location = room
            return row
        }
        var progress = HouseholdProgress()
        progress.toggle("Garage")
        progress[.airFilter] = .later
        let content = HouseholdAreaContent(.systems, lists: lists, progress: progress)
        XCTAssertEqual(content.later.count, 2)
        XCTAssertEqual(content.later.saved.first?.householdName, "The furnace (Garage)")
        XCTAssertEqual(content.later.deferred.map(MacHomeAdding.suggestion), [.shortcut(.airFilter, subject: nil)])
        XCTAssertEqual(HomeDetails.airFilter(in: page(.appliance)).current, .clear)
    }

    @MainActor
    func testSaveRevealsTheRowOrOffersOpenAndKeepsUndo() {
        var lists = HomeLists.empty
        lists.appliances = [summary("unit", "Fridge", type: .appliance, kind: "fridge")]
        let router = MacRouter()
        router.section = .home
        router.finishHouseholdSave("unit", note: "Added", entry: "entry", area: .kitchen, lists: lists)
        XCTAssertNil(router.selectedEntityID)
        XCTAssertEqual(MacHomeNav.shared.lastArea, .kitchen)
        XCTAssertEqual(MacHomeNav.shared.lastAdded, "unit")
        XCTAssertEqual(router.toast?.undoEntry, "entry")
        router.finishHouseholdSave("unit", note: "Added", entry: "entry", area: .systems, lists: lists)
        XCTAssertEqual(router.toast?.message, "Added in Kitchen")
        XCTAssertEqual(router.toast?.link?.label, "Open")
        XCTAssertNil(router.selectedEntityID)
        router.toast?.link?.go()
        XCTAssertEqual(router.selectedEntityID, "unit")
        router.backFromHomePage()
        router.homeSearchText = "fridge"
        router.finishHouseholdSave("unit", note: "Added", entry: "entry", area: nil, lists: lists)
        XCTAssertEqual(router.selectedEntityID, "unit")
        XCTAssertEqual(router.toast?.undoEntry, "entry")
        router.removeHomePages(["unit"])
        XCTAssertEqual(router.homeSearchText, "fridge")
        XCTAssertNil(router.selectedEntityID)
    }

    @MainActor
    func testBackRestoresOnlyTheSearchThatOpenedThisPage() {
        let router = MacRouter()
        router.homeSearchText = "Honda"
        router.openHomeResult("car")
        XCTAssertEqual(router.selectedEntityID, "car")
        XCTAssertTrue(router.homeSearchText.isEmpty)
        router.backFromHomePage()
        XCTAssertNil(router.selectedEntityID)
        XCTAssertEqual(router.homeSearchText, "Honda")
        router.openHomeResult("car")
        router.returnToStart(.home)
        XCTAssertNil(router.homeResultsQuery)
        router.openEntity("fridge")
        router.backFromHomePage()
        XCTAssertTrue(router.homeSearchText.isEmpty)
    }

    @MainActor
    func testRelatedPagesBacktrackThenRestoreTheSelectedSearchResult() {
        let router = MacRouter()
        router.section = .home
        router.homeSearchText = "basement filter"
        router.openHomeResult("furnace")
        router.openRelatedEntity("heating")
        XCTAssertNil(router.homeResultsQuery)
        XCTAssertEqual(router.previousHomeID, "furnace")
        router.backFromHomePage()
        XCTAssertEqual(router.selectedEntityID, "furnace")
        router.openRelatedEntity("heating")
        router.openRelatedEntity("furnace")
        XCTAssertEqual(router.homeVisits.map(\.id), ["furnace"])
        router.backFromHomePage()
        XCTAssertEqual(router.homeSearchText, "basement filter")
        XCTAssertEqual(router.returnedHomeResult, "furnace")
        router.homeSearchText = "fridge"
        XCTAssertNil(router.returnedHomeResult)
    }

    @MainActor
    func testMissingResultDoesNotSelectItsChildInTheOriginalSearch() {
        let router = MacRouter()
        router.homeSearchText = "filter"
        router.openHomeResult("furnace")
        router.openRelatedEntity("heating")
        router.removeHomePages(["furnace"])
        router.backFromHomePage()
        XCTAssertEqual(router.homeSearchText, "filter")
        XCTAssertNil(router.returnedHomeResult)
    }

    @MainActor
    func testMissingAncestorAndUndoKeepOnlyVisitedPagesAndAnExternalLinkResets() {
        let router = MacRouter()
        router.section = .home
        router.selectedEntityID = "car"
        router.homeSearchText = "filter"
        router.openHouseholdItem("furnace")
        router.openRelatedEntity("heating")
        router.removeHomePages(["furnace"])
        XCTAssertEqual(router.selectedEntityID, "heating")
        router.removeHomePages(["heating"])
        XCTAssertEqual(router.homeSearchText, "filter")
        XCTAssertNil(router.returnedHomeResult)
        XCTAssertEqual(router.selectedEntityID, "car")
        router.openEntity("vet")
        router.backFromHomePage()
        XCTAssertNil(router.selectedEntityID)
        XCTAssertTrue(router.homeSearchText.isEmpty)
        for i in 0..<50 { router.openRelatedEntity("item-\(i)") }
        XCTAssertEqual(router.homeVisits.count, 32)
        router.returnToStart(.home)
        XCTAssertTrue(router.homeVisits.isEmpty)
    }

    func testAreasAndShortcutsUseTheSameEntryPointAsThePhone() {
        var lists = HomeLists.empty
        lists.vehicles = [summary("car", "The Honda", type: .vehicle, kind: "car")]
        XCTAssertEqual(HouseholdArea.vehicles.records(in: lists).map(\.id), ["car"])
        let item = HouseholdArea.kitchen.suggestions(in: lists).first { $0.kind.id == "fridge" }
        guard let item else { return XCTFail("Fridge is missing") }
        var draft = AddDraft(root: .search)
        draft.start(item.action, direct: true)
        XCTAssertEqual(draft.stack, [.applianceBrand])
        draft.start(.vehicle(kind: "car", make: "Honda", model: "Pilot"))
        XCTAssertEqual(draft.stack, [.search, .vehicleYear])
    }



    // MARK: Home's rows

    func testACarsLineIsWhicheverOfYearMakeAndModelAreKnown() {
        var car = summary("v1", "The Honda", type: .vehicle, kind: "car", label: "Car")
        car.make = "Honda"
        XCTAssertEqual(MacHomeLines.line(car), "Honda")
        car.year = 2019
        car.model = "CR-V"
        XCTAssertEqual(MacHomeLines.line(car), "2019 Honda CR-V")
    }

    func testSomethingAtHomeSaysItsBrandAndWhereItIs() {
        var furnace = summary("a1", "The furnace", type: .appliance, kind: "furnace", label: "Furnace")
        furnace.make = "Carrier"
        furnace.location = "basement"
        XCTAssertEqual(MacHomeLines.line(furnace), "Carrier, in the basement")
        XCTAssertEqual(MacHomeLines.symbol(furnace, in: .empty), "flame")
    }

    func testAHelpersLineSaysForWhom() {
        var vet = summary("p1", "Paws & Claws", type: .provider, kind: "vet", label: "Vet")
        vet.jobs = [Job(id: "u1", other: "a1", otherName: "Biscuit", job: "vet", jobLabel: "Vet"),
                    Job(id: "u2", other: "a1", otherName: "Biscuit", job: "groomer", jobLabel: "Groomer")]
        XCTAssertEqual(MacHomeLines.line(vet), "Biscuit's vet and groomer")
        vet.jobs = []
        XCTAssertEqual(MacHomeLines.line(vet), "Vet")
    }

    func testAGoneRowSaysWhyAndWhen() {
        var subaru = summary("v2", "The Subaru", type: .vehicle, kind: "car")
        subaru.left = Left(on: "2026-10-03", why: "sold", whyLabel: "Sold")
        XCTAssertEqual(MacHomeLines.goneLine(subaru), "Sold, October 3, 2026")
    }

    func testTheFamilyIsWhoLivesHereThenTheAnimalsAndTheRestAreAway() {
        var lists = HomeLists.empty
        var gran = summary("g", "Gran", type: .person, kind: "adult")
        gran.livesHere = false
        lists.people = [summary("s", "Sam", type: .person, kind: "adult"), gran]
        lists.animals = [summary("b", "Biscuit", type: .animal, kind: "dog")]
        XCTAssertEqual(MacHomeLines.family(lists).map(\.name), ["Sam", "Biscuit"])
        XCTAssertEqual(MacHomeLines.away(lists).map(\.name), ["Gran"])
    }

    func testTheLetterSkipsALeadingThe() {
        XCTAssertEqual(MacAvatarView.letter(of: "The Honda"), "H")
        XCTAssertEqual(MacAvatarView.letter(of: "the furnace"), "F")
        XCTAssertEqual(MacAvatarView.letter(of: "Biscuit"), "B")
    }

    // MARK: Search

    func testSearchSpeaksInTheIPhonesWords() {
        XCTAssertEqual(HomeSearch.prompt("The Riveras"), "Search the Riveras' home")
        XCTAssertEqual(HomeSearch.nothing(" Dr Lee "), "Nothing matches \u{201C}Dr Lee\u{201D}.")
        let gone = Found(id: "x", name: "The Subaru", matched: "The Subaru", entityType: .vehicle, kind: "car", gone: true, score: 90)
        XCTAssertEqual(HomeSearch.line(gone, kindLabel: "Car"), "No longer here")
        let dog = Found(id: "b", name: "Biscuit", matched: "the dog", entityType: .animal, kind: "dog", gone: false, score: 90)
        XCTAssertEqual(HomeSearch.line(dog, kindLabel: "Dog"), "The dog")
    }

    func testFilterSearchKeepsTheUnitAndLastChangeDistinct() {
        let found = Found(id: "unit", name: "Furnace", matched: "Air filter · 16x25x1", entityType: .appliance,
                          kind: "furnace", gone: false, score: 85)
        XCTAssertEqual(HomeSearch.line(found, kindLabel: "Furnace", location: "Garage"), "Garage · Air filter · 16x25x1")
        let supply = HouseholdSupply(detail: "filter_size", label: "Air filter", locationDetail: "filter_location",
                                     work: "filter", item: "Air filter 16x25x1")
        let repair = ServiceRecord(id: "one", work: "repair", on: PartialDate("2026-08-10"), odometer: nil, unit: nil, note: nil)
        let change = ServiceRecord(id: "two", work: "filter", on: PartialDate("2025"), odometer: nil, unit: nil, note: nil)
        let history = ServiceHistory(options: [], records: [repair, change])
        XCTAssertEqual(supply.lastChange(in: history), "Last changed · 2025")
    }

    // MARK: A page

    func testAPagesSummaryIsTheIPhonesLine() {
        let biscuit = page(.animal, columns: [detail("kind", .text("dog"), kind: "choice", label: "Dog"), detail("breed", .text("Cocker spaniel")),
                                              detail("born", .text("2022-06"), kind: "day_optional")])
        XCTAssertEqual(PageSummary.line(biscuit, today: today), "Cocker spaniel, 4 years old.")
        let nora = page(.person, name: "Nora", columns: [detail("role", .text("child")), detail("birthday", .text("2017-03-03"), kind: "day_year_optional"),
                                                         detail("lives_here", .bool(false), kind: "yes_no")])
        XCTAssertEqual(PageSummary.line(nora, today: today), "9 years old. Turns 10 on March 3. Doesn't live here.")
    }

    func testValuesAreSaidInWordsAndTheAccountIsFourDots() {
        XCTAssertEqual(HomeWords.value(detail("born", .text("2018-05-09"), kind: "day_optional")), "May 9, 2018")
        XCTAssertEqual(HomeWords.value(detail("oil_change_every", .text("P90D"), kind: "length")), "Every 90 days")
        XCTAssertEqual(HomeWords.value(detail("filter_every", .text("P3M"), kind: "length")), "Every 3 months")
        XCTAssertEqual(HomeWords.value(detail("installed_between", .text("2016/2021"))), "Between 2016 and 2021")
        XCTAssertEqual(HomeWords.value(detail("account", .text("12 3344 4471"))), "••••4471")
        XCTAssertEqual(HomeWords.value(detail("account", .text("4471"))), "••••")
    }

    func testWhoSetThisReadsTheRightLine() {
        XCTAssertEqual(HomeSaving.whoSetLine(.detail("breed"), type: .animal)?.table, "animal")
        XCTAssertEqual(HomeSaving.whoSetLine(.detail("breed"), type: .animal)?.column, "breed")
        XCTAssertEqual(HomeSaving.whoSetLine(.detail("microchip"), type: .animal)?.table, "entity")
        XCTAssertEqual(HomeSaving.whoSetLine(.detail("microchip"), type: .animal)?.column, "details/microchip")
        XCTAssertEqual(HomeSaving.whoSetLine(.free("Favourite toy"), type: .animal)?.column, "details/free:Favourite toy")
        XCTAssertNil(HomeSaving.whoSetLine(.free(nil), type: .animal))
    }

    func testEditSendsOnlyWhatChangedSoAnUnsetKindStaysUnset() {
        let start: [String: HomeDetailValue] = ["kind": .clear, "breed": .text("Beagle")]
        let now: [String: HomeDetailValue] = ["kind": .clear, "breed": .text("Cocker spaniel")]
        let changed = HomeEditing.changed(start: start, now: now, order: ["kind", "breed"])
        XCTAssertEqual(changed.map(\.id), ["breed"])
    }

    func testDeleteAsksInTheIPhonesWordsAndIsOfferedOnlyWhereItCanBeDone() {
        let furnace = page(.appliance, name: "The furnace")
        XCTAssertEqual(HomeDeleting.question(furnace), "Delete the furnace?")
        XCTAssertEqual(HomeDeleting.deletedNote(furnace), "The furnace was deleted.")
        XCTAssertFalse(HomeDeleting.offered(type: .appliance, childsDevice: true, isMe: false, hasPhone: false))
        XCTAssertFalse(HomeDeleting.offered(type: .person, childsDevice: false, isMe: false, hasPhone: true))
        XCTAssertFalse(HomeDeleting.offered(type: .person, childsDevice: false, isMe: true, hasPhone: false))
        XCTAssertTrue(HomeDeleting.offered(type: .person, childsDevice: false, isMe: false, hasPhone: false))
    }

    func testAChildsMacShowsWhoSomeoneIsButDoesntChangeIt() {
        XCTAssertFalse(HomeChildRules.mayChange("role", of: .person, childsDevice: true))
        XCTAssertFalse(HomeChildRules.mayChange("lives_here", of: .person, childsDevice: true))
        XCTAssertTrue(HomeChildRules.mayChange("birthday", of: .person, childsDevice: true))
        XCTAssertFalse(HomeChildRules.mayLeave(.person, childsDevice: true))
    }

    func testReasonsForLeavingKeepOneOrder() {
        let reasons = [Choice(id: "passed_away", label: "Passed away"), Choice(id: "sold", label: "Sold"), Choice(id: "replaced", label: "Replaced")]
        XCTAssertEqual(HomeGoneReasons.ordered(reasons).map(\.id), ["sold", "replaced", "passed_away"])
        XCTAssertEqual(HomeGoneReasons.movedNote("The Subaru"), "The Subaru moved to No longer here.")
    }

    func testADateNothingActsOnOffersATodoOnceAndTitlesIt() throws {
        let defaults = try XCTUnwrap(UserDefaults(suiteName: "mac-home-tests-\(UUID().uuidString)"))
        XCTAssertTrue(MacDateTodoOffer.firstTime(entity: "e1", detail: "rabies_due", defaults))
        XCTAssertFalse(MacDateTodoOffer.firstTime(entity: "e1", detail: "rabies_due", defaults))
        let honda = page(.vehicle, name: "The Honda")
        XCTAssertEqual(MacDetailSheet.todoTitle("Inspection due", honda), "Renew the Honda's inspection")
    }

    func testTheNextThingIsTheSoonestAndABirthdayComesFromTheBirthday() {
        var nora = page(.person, name: "Nora", columns: [detail("birthday", .text("2017-03-03"), kind: "day_year_optional")])
        nora.nextBirthday = NextBirthday(event: "b", day: Day("2027-03-03")!, turns: 10)
        let items = PageComing.items(nora)
        guard case .birthday(let b)? = items.first else { return XCTFail("no birthday") }
        XCTAssertEqual(b.title, "Nora's birthday")
        XCTAssertEqual(b.turns, "Turns 10")
        XCTAssertEqual(PageComing.heading(nora), "What's on for Nora")
    }

    // MARK: Adding

    func testAHelperWithNoNameIsNamedByWhatTheyDo() throws {
        var draft = AddDraft(root: .helperDoes)
        draft.chooseDoes("plumber")
        XCTAssertEqual(draft.thingName, "Your plumber")
        XCTAssertEqual(draft.addButton, "Add your plumber")
        XCTAssertTrue(draft.helper.forWhom.isEmpty)
        draft.toggle(.household)
        guard case .add(let new, let with)? = HelperSaving.call(draft.helper) else { return XCTFail("no call") }
        XCTAssertEqual(new.name, "Your plumber")
        XCTAssertEqual(with.looksAfter.count, 1)
    }

    func testSharedDentistAddsBothPatientsAndReusesTheSavedPractice() {
        var lists = HomeLists.empty
        lists.people = ["Eli", "Nora"].map { summary($0, $0, type: .person, kind: "child") }
        var draft = AddDraft(root: .search)
        draft.start(.helper("dentist"), subject: "Eli", direct: true)
        draft.typed("River Dental")
        draft.toggle(.entity("Nora"))
        XCTAssertEqual(ProviderLinks(draft.helper, lists: lists).summary, "Dentist for Eli and Nora")
        guard case .add(_, let with) = HelperSaving.call(draft.helper, lists: lists) else { return XCTFail() }
        XCTAssertEqual(with.looksAfter.map(\.entity), ["Eli", "Nora"])
        var dentist = summary("clinic", "River Dental", type: .provider, kind: "dentist")
        dentist.jobs = [Job(id: "first", other: "Eli", otherName: "Eli", job: "dentist", jobLabel: "Dentist")]
        lists.providers = [dentist]
        draft.chooseExisting(dentist.id, name: dentist.name)
        guard case .uses(let id, let ids, _) = HelperSaving.call(draft.helper, lists: lists) else { return XCTFail() }
        XCTAssertEqual(id, dentist.id)
        XCTAssertEqual(ids, ["Nora"])
    }

    func testWhoLooksAfterLeavesTheLinkForTheParentEditor() throws {
        var lists = HomeLists.empty
        lists.people = [summary("Eli", "Eli", type: .person, kind: "child")]
        var draft = AddDraft(root: .search)
        draft.start(.helper("dentist"), subject: "Eli", direct: true)
        draft.typed("River Dental")
        let today = try XCTUnwrap(Day(year: 2026, month: 12, day: 17))
        for returning in [true, false] {
            let review = try XCTUnwrap(AdditionReview(draft, today: today, lists: lists, id: "clinic", linkInParent: returning))
            guard case .add(_, let extra) = review.action else { return XCTFail() }
            XCTAssertEqual(extra.id, "clinic")
            XCTAssertEqual(extra.looksAfter.map(\.entity), returning ? [] : ["Eli"])
            XCTAssertEqual(review.job, "dentist")
        }
    }

    func testWhatMapsBroughtGoesWhenAnotherNameIsTyped() {
        var draft = AddDraft(root: .helperDoes)
        draft.chooseDoes("vet")
        draft.found(FoundHelper(name: "Paws & Claws", phone: "555-0142", address: "1 Elm St"), from: .maps)
        XCTAssertEqual(draft.helper.phone, "555-0142")
        draft.typed("Dr. Patel")
        XCTAssertEqual(draft.helper.phone, "")
        XCTAssertEqual(draft.helper.address, "")
    }

    @MainActor
    func testSomeoneNewForWhoLooksAfterSkipsWhoFor() {
        let model = MacAddModel(start: .helper, returning: true)
        model.draft.chooseDoes("vet")
        model.draft.typed("Paws & Claws")
        model.afterWho()
        XCTAssertEqual(model.draft.current, .helperReview)
    }

    @MainActor
    func testVehicleReviewKeepsTheWayBackAndDoesNotChooseAYear() {
        let model = MacAddModel(start: .vehicle, returning: false)
        model.draft.chooseKind("car")
        model.draft.chooseMake("Honda")
        model.draft.chooseModel("Pilot", body: .suv)
        model.addVehicle()
        XCTAssertEqual(model.draft.current, .vehicleMore)
        XCTAssertNil(model.draft.vehicle.year)
        XCTAssertFalse(model.finished)
        model.draft.path.removeLast()
        XCTAssertEqual(model.draft.current, .vehicleYear)
        XCTAssertTrue(model.draft.showsSaveNow(on: .vehicleYear))
        XCTAssertFalse(model.draft.showsSaveNow(on: .vehicleMore))
        XCTAssertEqual(VehicleSaving.typedYear("1979"), 1979)
        XCTAssertNil(VehicleSaving.typedYear("202"))
        XCTAssertFalse(model.delivery.token.isEmpty)
        XCTAssertNotEqual(model.delivery.token, MacAddModel(start: .vehicle, returning: false).delivery.token)
    }

    func testPartialServiceDateAndCareSummary() {
        var form = ServiceForm()
        form.work = ["brakes", "oil_change"]
        form.date = DateDraft(month: 3, year: 2024)
        XCTAssertEqual(form.draft(correcting: false, today: today)?.on?.description, "2024-03")
        let visit = ServiceRecord(id: "v", work: "vet_visit", on: nil, odometer: nil, unit: nil, note: "Biscuit")
        XCTAssertEqual(visit.summary, "Date unknown")
        XCTAssertEqual(HomeContact.url("outage_phone", "555-0100")?.absoluteString, "tel:5550100")
    }

    func testTheSameKindAndNameIsAlreadyHere() {
        var lists = HomeLists.empty
        lists.appliances = [summary("a1", "The furnace", type: .appliance, kind: "furnace")]
        var draft = AddDraft(root: .applianceKind)
        draft.chooseApplianceKind("furnace")
        XCTAssertEqual(AddDuplicates.find(draft, lists: lists)?.id, "a1")
        draft.chooseApplianceKind("dishwasher")
        XCTAssertNil(AddDuplicates.find(draft, lists: lists))
    }

    func testEnergySetupCanStopEarlyAndKeepsUnitsSeparate() throws {
        var draft = AddDraft(root: .applianceKind)
        draft.chooseApplianceKind("solar_panels")
        draft.chooseBrand("")
        XCTAssertEqual(draft.current, .applianceReview)
        XCTAssertTrue(draft.canSave)
        draft.appliance.energy[.panels] = "0"
        XCTAssertFalse(draft.canSave)
        XCTAssertNil(ApplianceSaving.fields(draft.appliance, today: today))
        draft.appliance.energy[.panels] = "24"
        draft.appliance.energy[.power] = "7.25"
        let solar = try XCTUnwrap(ApplianceSaving.fields(draft.appliance, today: today)).1
        XCTAssertEqual(solar.details, ["panel_count": .number(24), "system_size": .text("7.25")])
        XCTAssertTrue(solar.todos.isEmpty)
        draft.go(to: .applianceKind)
        draft.chooseApplianceKind("home_battery")
        draft.appliance.energy[.storage] = "13.5"
        draft.appliance.energy[.app] = " River "
        let battery = try XCTUnwrap(ApplianceSaving.fields(draft.appliance, today: today)).1
        XCTAssertEqual(battery.details, ["storage_capacity": .text("13.5"), "monitoring_app": .text("River")])
        XCTAssertTrue(battery.todos.isEmpty)
    }

    func testAFurnaceSetsItsFilterToDoAsTheCoreReadsALength() throws {
        var a = ApplianceDraft(kind: "furnace")
        a.age = .fiveToTen
        a.filterLast = .oneToThree
        a.filterSize = "16 × 25 × 1"
        a.location = "Basement"
        let review = try exampleAppliance(a, today: today, [(.airFilter, "2026-12-30", "P3M")])
        let (new, with) = try XCTUnwrap(review.addition(a, today: today, id: "furnace"))
        XCTAssertEqual(new.name, "The furnace")
        XCTAssertEqual(with.details["installed_between"], .text("2016/2021"))
        XCTAssertEqual(with.todos.count, 1)
        guard case .repeats(let every, _) = with.todos[0].timing else { return XCTFail("not repeating") }
        XCTAssertEqual(every.description, "P3M")
        guard case .appliance(let f) = new.fields, case .set(let place) = f.location else { return XCTFail("no place") }
        XCTAssertEqual(place, "basement")
    }

    func testAFilterCodeIsIndependentOfAnOptionalSchedule() throws {
        var a = ApplianceDraft(kind: "fridge", waterFilter: true, waterFilterModel: " RV-104 ")
        a.filterLocation = " Upper right "
        let onlyCode = try XCTUnwrap(ApplianceSaving.fields(a, today: today)).1
        XCTAssertEqual(onlyCode.details["water_filter_location"], .text("Upper right"))
        XCTAssertEqual(onlyCode.details["water_filter_model"], .text("RV-104"))
        XCTAssertEqual(onlyCode.details["has_water_filter"], .bool(true))
        XCTAssertTrue(onlyCode.todos.isEmpty)
        a.remindAboutFilter = true
        XCTAssertEqual(a.filterMonths, 6)
        a.filterMonths = 4
        a.filterChange = .thisMonth
        let review = try exampleAppliance(a, today: today, [(.waterFilter, "2027-03-30", "P4M")])
        XCTAssertEqual(review.input.choices, ApplianceChoices(today: today, last: .thisMonth, filterMonths: 4))
        let todo = try XCTUnwrap(review.addition(a, today: today, id: "fridge")?.1.todos.first)
        guard case .repeats(let every, let due) = todo.timing else { return XCTFail("missing interval") }
        XCTAssertEqual(every.description, "P4M")
        XCTAssertEqual(due, Day("2027-03-30"))
        XCTAssertEqual(todo.note, "Filter: RV-104")
        a.waterFilter = false
        XCTAssertFalse(a.remindAboutFilter)
        XCTAssertNil(a.waterFilterModel)
        XCTAssertNil(a.filterLocation)
        let noFilter = try XCTUnwrap(ApplianceSaving.fields(a, today: today)).1
        XCTAssertEqual(noFilter.details, ["has_water_filter": .bool(false)])
        XCTAssertTrue(noFilter.todos.isEmpty)
    }

    func testSealedSmokeAlarmsAreTestedOnly() throws {
        var a = ApplianceDraft(kind: "smoke_alarm")
        a.batteriesLast = .lastYear
        a.batteryType = "sealed"
        XCTAssertNil(a.batteriesLast)
        XCTAssertNil(ApplianceSaving.choices(a, today: today).last)
        a.remindAboutTests = true
        let test = try exampleAppliance(a, today: today, [(.alarmTest, "2026-12-07", "P1M")])
        XCTAssertTrue(test.input.choices.monthlyTests)
        XCTAssertEqual(test.lines.map(\.title), ["Test the smoke alarms"])
        a.batteryType = "9-volt"
        XCTAssertFalse(a.remindAboutBatteries)
        a.remindAboutBatteries = true
        let both = try exampleAppliance(a, today: today, [(.batteries, "2026-12-07", "P1Y"), (.alarmTest, "2026-12-07", "P1M")])
        XCTAssertEqual(both.input.choices.last, .dontKnow)
        XCTAssertEqual(both.lines.map(\.title), ["Change the smoke alarm batteries", "Test the smoke alarms"])
    }

    func testACarIsNamedAndDrawnByItsModelAndItsRegistrationSetsItsToDo() throws {
        var draft = AddDraft(root: .vehicleKind)
        draft.chooseKind("car")
        draft.chooseMake("Honda")
        draft.chooseModel("Pilot", body: .suv)
        draft.vehicle.year = 2019
        draft.registration(month: .init(month: 3, firstYear: 2027))
        XCTAssertEqual(draft.vehicle.suggestedNames, ["The Pilot", "The Honda", "The car"])
        let new = try XCTUnwrap(VehicleSaving.add(draft.vehicle))
        XCTAssertEqual(new.name, "The Pilot")
        XCTAssertEqual(new.picture, "body-suv")
        XCTAssertEqual(VehicleSaving.registrationLine(draft.vehicle, due: try XCTUnwrap(Day("2027-03-17"))).title, "Renew the Pilot's registration")
    }

    func testAVINIsCheckedAndSaysWhatItGives() {
        let vin = VIN.normalized("5fn yf6h5 9kb047312")!
        XCTAssertEqual(VINWords.found(vin, thisYear: 2026), "2019 Honda")
        XCTAssertFalse(VIN.checks("5FNYF6H50KB047312"))
    }

    func testTypingDogOpensNewPetWithDogChosen() {
        XCTAssertEqual(MacAddWords.formKind(.pet, query: "dog"), "dog")
        XCTAssertEqual(MacAddWords.formKind(.pet, query: "kitten"), "cat")
        XCTAssertNil(MacAddWords.formKind(.pet, query: "pet"))
        XCTAssertNil(MacAddWords.formKind(.someone, query: "dog"))
    }

    func testAPetsKindNamesItButAPersonsDoesnt() {
        XCTAssertEqual(HomeAdding.nameFromKind(.pet, "dog"), "The dog")
        XCTAssertNil(HomeAdding.nameFromKind(.pet, "other"))
        XCTAssertNil(HomeAdding.nameFromKind(.someone, "child"))
        XCTAssertEqual(HomeAdding.stillNeeded(.someone), "Type their name to add them.")
        let new = HomeAdding.newEntity(type: .person, name: " Gran ", kind: nil, livesHere: false, face: nil, values: [:])
        guard case .person(let f) = new.fields else { return XCTFail("not a person") }
        XCTAssertEqual(new.name, "Gran")
        XCTAssertEqual(f.role, .keep)
        XCTAssertEqual(f.livesHere, .set(false))
    }

    func testTheLabelsLineLosesItsName() {
        XCTAssertEqual(MacLabelReading.value("MODEL 59SC5A080S17--14"), "59SC5A080S17--14")
        XCTAssertEqual(MacLabelReading.value("S/N: 1234X"), "1234X")
        XCTAssertEqual(MacLabelReading.value("Carrier"), "Carrier")
    }

    // MARK: Home's questions

    func testSkipIsThisMacsAndThreeADayIsEnough() {
        let net = GuidedQuestion(id: "internet", ask: "Who's your internet with?", answer: "provider", no: "No internet", hint: nil, choices: [])
        let vet = GuidedQuestion(id: "vet", ask: "Who's your vet?", answer: "provider", no: "No vet", hint: nil, choices: [])
        let cards = HomeQuestions.cards([net, vet], lists: .empty)
        var memory = HomeQuestionMemory()
        memory.skip("internet", today: today)
        XCTAssertEqual(HomeQuestions.current(cards, memory: memory, today: today)?.id, "vet")
        XCTAssertEqual(HomeQuestions.more(cards, memory: memory, today: today).map(\.id), ["internet"])
        for _ in 0..<3 { memory.answered("x", today: today) }
        XCTAssertNil(HomeQuestions.current(cards, memory: memory, today: today))
        XCTAssertNotNil(HomeQuestions.current(cards, memory: memory, today: today.adding(days: 1)))
    }

    func testAQuestionNamesTheOneItsFor() {
        var lists = HomeLists.empty
        lists.animals = [summary("b", "Biscuit", type: .animal, kind: "dog")]
        let vet = GuidedQuestion(id: "vet", ask: "Who's Biscuit's vet?", answer: "provider", no: "No vet", hint: nil, choices: [])
        XCTAssertEqual(HomeQuestions.ask(.core(vet), lists: lists), "Who's Biscuit's vet?")
        XCTAssertEqual(HomeQuestions.filedNote("Elm Street Vets", vet, whose: ["Biscuit"]), "Elm Street Vets is Biscuit's vet.")
        let pets = GuidedQuestion(id: "pets", ask: "Do you have any pets?", answer: "none_or_names", no: "No pets", hint: nil, choices: [])
        XCTAssertEqual(HomeQuestions.cards([pets], lists: lists).first?.ask, "Any more pets?")
    }

    // MARK: The face tray and notes

    func testTheTrayOffersTheKindsOwnFaces() {
        let faces = [Face(id: "animal-01", kind: "animal", file: "animal-01.jpg", label: "A cocker spaniel", group: nil, order: 1),
                     Face(id: "animal-02", kind: "animal", file: "animal-02.jpg", label: "A tabby cat", group: nil, order: 2),
                     Face(id: "person-01", kind: "person", file: "person-01.jpg", label: "Curly hair", group: "grown-ups", order: 3)]
        XCTAssertEqual(FaceTrayOrder.own(for: .animal, kind: "dog", all: faces).map(\.id), ["animal-01"])
        XCTAssertEqual(FaceTrayOrder.own(for: .person, kind: "adult", all: faces).map(\.id), ["person-01"])
        XCTAssertEqual(FaceTrayOrder.letterCaption(isSelf: false), "Their letter")
    }

    func testAPhotoIsCutUnderTheCircle() {
        let r = MacPhotoCrop.rect(pixels: CGSize(width: 2000, height: 1000), diameter: 260, offset: .zero, zoom: 1)
        XCTAssertEqual(r, CGRect(x: 500, y: 0, width: 1000, height: 1000))
        let zoomed = MacPhotoCrop.rect(pixels: CGSize(width: 2000, height: 1000), diameter: 260, offset: CGSize(width: 130, height: 0), zoom: 2)
        XCTAssertEqual(zoomed.width, 500, accuracy: 1)
        XCTAssertEqual(zoomed.midX, 750, accuracy: 1)
    }

    @MainActor
    func testUndoTakesBackEveryEntryNewestFirst() {
        let toast = MacToast(message: "Added", undoEntry: "e1", undoAlso: ["e2", "e3"])
        XCTAssertEqual(toast.undoing, ["e3", "e2", "e1"])
    }

    // MARK: The recheck

    @MainActor
    func testTheJustAddedRowIsStillScrolledToAfterItsFlash() {
        MacHomeNav.shared.justAdded("new1", area: .systems)
        MacHomeNav.shared.flashed()
        XCTAssertNil(MacHomeNav.shared.added)
        XCTAssertEqual(MacHomeNav.shared.lastAdded, "new1")
    }

    @MainActor
    func testAContactThisMacCantOpenSaysSo() {
        XCTAssertEqual(MacContactActions.cantOpen("phone"), "This Mac can't place the call.")
        XCTAssertNotEqual(MacContactActions.cantOpen("address"), MacContactActions.cantOpen("phone"))
    }

    func testAskAboutSaysWhenThisMacCantRunIt() throws {
        XCTAssertTrue(MacAskAboutWords.cantRun(model: nil, fitting: []))
        let small = try XCTUnwrap(SmallModel.all.first)
        XCTAssertFalse(MacAskAboutWords.cantRun(model: nil, fitting: [small]))
        XCTAssertTrue(MacAskAboutWords.cantRunLine.hasPrefix("This Mac doesn't have the memory to run Ask itself."))
        XCTAssertTrue(MacAskAboutWords.cantRunLine.contains("Settings"))
        XCTAssertEqual(MacAskAboutWords.stage(.loading), "Getting ready…")
    }

    func testSmokeAlarmsCountFromOneToNinetyNine() {
        XCTAssertEqual(MacAddWords.alarmCount(0), 1)
        XCTAssertEqual(MacAddWords.alarmCount(42), 42)
        XCTAssertEqual(MacAddWords.alarmCount(150), 99)
    }

    func testTurningLivesHereOffIsSeenSoTheStepsCanTakeIt() {
        XCTAssertTrue(MacEditMoving.turnsOff([(id: "lives_here", value: .yesNo(false))]))
        XCTAssertFalse(MacEditMoving.turnsOff([(id: "lives_here", value: .yesNo(true))]))
        XCTAssertFalse(MacEditMoving.turnsOff([(id: "phone", value: .text("555"))]))
    }

    func testAScooterIsDrawn() {
        XCTAssertEqual(BodyStyle(picture: "body-scooter"), .scooter)
    }

    func testTheMacSaysWhyItReadsAContact() {
        let words = Bundle.main.object(forInfoDictionaryKey: "NSContactsUsageDescription") as? String
        XCTAssertEqual(words, "Homefellow reads only the contact you choose, to fill in someone who helps.")
    }
}
