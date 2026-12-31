import XCTest
@testable import Homefellow

final class HouseholdCatalogTests: XCTestCase {
    func testPersonalPreviewVariantsProjectTheirOwnHousehold() async throws {
        let core = Core(runner: PreviewRunner())
        let previous = HomePreview.variant
        defer { HomePreview.variant = previous }
        for variant in [HomePreview.Variant.empty, .people, .one, .long] {
            HomePreview.variant = variant
            let lists = try await core.homeLists()
            XCTAssertTrue(HouseholdArea.kitchen.visible(in: lists))
            XCTAssertTrue(HouseholdArea.vehicles.visible(in: lists))
            let guide = try XCTUnwrap(lists.guide)
            let fridge = lists.appliances.first { $0.kind == "fridge" }
            let kitchen = try XCTUnwrap(guide.areas["kitchen"])
            XCTAssertEqual(kitchen.suggestions.contains { $0.kind == "fridge" }, fridge == nil)
            if let fridge { XCTAssertTrue(kitchen.rows.contains(fridge.id)) }
        }
    }

    @MainActor
    func testSearchFindsSavedPracticeInHousehold() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let key = HouseholdLookup.Request(query: "the vet", revision: store.revision, retry: 0)
        var result: HouseholdLookup?
        await HouseholdLookup.load(key, store: store, includeAgenda: true) { result = $0 }
        let match = try XCTUnwrap(result?.current(key)?.found.first)
        XCTAssertEqual(match.name, "Paws & Claws")
        XCTAssertEqual(match.id, store.lists.providers.first { $0.kind == "vet" }?.id)
        let today = store.today
        let page = try await store.read { try await $0.entityPage(match.id, today: today) }
        XCTAssertEqual(page.entityType, .provider)
        XCTAssertEqual(page.name, match.name)
    }

    func testShortcutsStartWhereTheUserLanded() {
        var draft = AddDraft(root: .search)
        draft.start(.appliance(kind: "fridge", brand: nil), direct: true)
        XCTAssertEqual(draft.stack, [.applianceBrand])
        XCTAssertTrue(draft.isAppliance)
        draft.chooseBrand("LG")
        draft.path.removeLast()
        XCTAssertEqual(draft.stack, [.applianceBrand])
        XCTAssertEqual(draft.appliance.brand, "LG")
        draft.start(.helper("doctor"), subject: "Sam", direct: true)
        XCTAssertEqual(draft.stack, [.helperWho])
        XCTAssertEqual(draft.helper.forWhom, [.entity("Sam")])
        draft.start(.vehicle(kind: "car", make: "Honda", model: "Pilot"))
        XCTAssertEqual(draft.stack, [.search, .vehicleYear])
        XCTAssertTrue(draft.isVehicle)
        draft.vehicle.plate = "RIVERAS"
        draft.go(to: .vehicleModel)
        draft.chooseModel("Pilot", body: .suv)
        XCTAssertEqual(draft.stack, [.search, .vehicleYear])
        draft.path.removeLast()
        draft.start(.vehicle(kind: "boat", make: nil, model: nil))
        XCTAssertEqual(draft.stack, [.search, .vehicleMore])
        XCTAssertEqual(draft.vehicle.plate, "")
        draft.start(.profile(job: "insurer", focus: "health_insurance", company: "Aetna"))
        XCTAssertEqual(draft.stack, [.search, .helperFor])
        XCTAssertFalse(draft.isVehicle)
    }

    @MainActor
    func testDuplicateConfirmationIsForOneItemOnly() throws {
        var lists = HomeLists.empty
        lists.appliances = [record("The furnace", "furnace"), record("The fridge", "fridge")]
        let model = AddModel(start: .search)
        model.draft.start(.appliance(kind: "furnace", brand: nil))
        model.confirmedDuplicate = try XCTUnwrap(model.duplicate(in: lists)?.id)
        XCTAssertNil(model.duplicate(in: lists))
        model.draft.start(.appliance(kind: "fridge", brand: nil))
        XCTAssertNotNil(model.duplicate(in: lists))
    }

    private func record(_ name: String, _ kind: String) -> EntitySummary {
        EntitySummary(id: name, name: name, picture: nil, kind: kind, kindLabel: nil)
    }

    func testLaterIsScopedToOneSubjectAndCountsOnlyPendingWork() throws {
        var lists = HomeLists.empty
        lists.animals = [record("Biscuit", "dog"), record("Pepper", "cat")]
        let vets = HouseholdArea.pets.suggestions(in: lists).filter { $0.kind.id == "vet" }
        XCTAssertEqual(vets.count, 2)
        var progress = HouseholdProgress()
        progress[vets[0]] = .later
        progress[vets[1]] = .hidden
        progress.toggle("Biscuit")
        let restored = HouseholdProgress(progress.data)
        XCTAssertEqual(restored, progress)
        XCTAssertEqual(HouseholdAreaContent(.pets, lists: lists, progress: restored).later.count, 2)
        XCTAssertEqual(HouseholdAreaContent(.pets, lists: .empty, progress: restored).later.count, 0)
        progress[vets[1]] = nil
        XCTAssertNil(progress[vets[1]])
        XCTAssertEqual(progress[vets[0]], .later)
    }

    @MainActor
    func testAreasWaitForAListReadAndNeverOfferReadOnlyAddsOrFetchPages() async {
        let runner = CapturingRunner()
        let store = HomeStore(runner: runner, preview: true)
        XCTAssertTrue(store.householdAreas.isEmpty)
        await store.refresh()
        let start = runner.names.count
        XCTAssertTrue(store.householdAreas.contains { $0.id == .kitchen && $0.saved.isEmpty })
        store.isReadOnly = true
        let areas = store.householdAreas
        XCTAssertFalse(areas.isEmpty)
        XCTAssertTrue(areas.allSatisfy { !$0.saved.isEmpty && $0.suggestions.isEmpty && !$0.showFilter })
        XCTAssertTrue(HouseholdLater.groups(areas).isEmpty)
        // Initial refresh reports key sync asynchronously. Every other command here is unexpected.
        XCTAssertEqual(runner.names.dropFirst(start).filter { $0 != "set_key_sync" }, [])
    }

    func testHomeBoardUsesSavedFactsAndPreservesDistinctRooms() {
        var lists = HomeLists.empty
        let area = HouseholdArea.systems
        XCTAssertEqual(HouseholdArea.kitchen.summary([]), "Add a fridge or oven")
        XCTAssertEqual(area.suggestions(in: lists).prefix(2).map(\.kind.id), ["furnace", "air_conditioner"])
        XCTAssertFalse(area.suggestions(in: lists).contains(.airFilter))
        let units = ["Basement", "Attic"].map {
            EntitySummary(id: $0, name: "The furnace", picture: nil, kind: "furnace", kindLabel: "Furnace",
                          entityType: .appliance, make: "Carrier", location: $0)
        }
        lists.appliances = units
        XCTAssertEqual(lists.filterUnits.map(\.householdName), ["Carrier furnace (Basement)", "Carrier furnace (Attic)"])
        let systems = HouseholdAreaContent(area, lists: lists, progress: HouseholdProgress())
        XCTAssertTrue(systems.showFilter)
        XCTAssertFalse(systems.suggestions.contains(.airFilter))
        lists.appliances.append(units[0])
        let saved = area.records(in: lists)
        XCTAssertEqual(saved.count, 2)
        XCTAssertTrue(area.summary(saved).contains("Basement"))
        XCTAssertTrue(area.summary(saved).contains("Attic"))
    }

    func testAskKeepsTheSubjectOfOtherwiseIdenticalProviders() {
        var lists = HomeLists.empty
        lists.providers = ["Bluebird", "Silver"].map { name in
            let link = Job(id: name, other: name, otherName: name, job: "insurer", jobLabel: "Insurer")
            return EntitySummary(id: name, name: "Rivera Mutual", picture: nil, kind: "insurer", kindLabel: "Insurer",
                                 entityType: .provider, jobs: [link], providerFocus: Choice(id: "car_insurance", label: "Car insurance"))
        }
        XCTAssertEqual(lists.askSubject(id: "Bluebird", fallback: "Rivera Mutual"), "Rivera Mutual (Car insurance, Bluebird)")
        lists.providers[0].jobs = nil
        XCTAssertEqual(lists.askSubject(id: "Bluebird", fallback: "Rivera Mutual"), "Rivera Mutual (Car insurance)")
    }

    func testLinkingSearchesAcrossVisibleFactsAndKeepsTheChosenIdentity() {
        var lists = HomeLists.empty
        lists.appliances = ["Attic", "Basement"].map { room in
            EntitySummary(id: room, name: "The furnace", picture: nil, kind: "furnace", kindLabel: "Furnace",
                          entityType: .appliance, make: "Trane", location: room)
        }
        let matches = lists.appliances.filter { PageLinks.matches($0, query: "  ATTiC  tra ") }
        XCTAssertEqual(matches.map(\.id), ["Attic"])
        XCTAssertEqual(HomeWords.linkLine("Heating", other: matches.first, fromProvider: true), "Heating · Trane, in the attic")
        var helper = HelperDraft()
        helper.does = "heating_and_cooling"
        helper.forWhom = [.entity("Attic")]
        let links = ProviderLinks(helper, lists: lists)
        XCTAssertEqual(links.faces, lists.appliances)
        XCTAssertEqual(links.pending, [.entity("Attic")])
        XCTAssertTrue(links.summary.contains("Trane furnace (Attic)"))
        let subject = lists.askSubject(id: "Attic", fallback: "the furnace")
        XCTAssertEqual(subject, "Trane furnace (Attic)")
        XCTAssertEqual(AskAbout.question(AskWording.pageQuestions[0], about: subject), "About Trane furnace (Attic): What details have we saved?")
        lists.appliances[1] = EntitySummary(id: "South", name: "Downstairs", picture: nil, kind: "furnace",
                                            kindLabel: "Furnace", entityType: .appliance)
        XCTAssertEqual(lists.askSubject(id: "Attic", fallback: "the furnace"), "Trane furnace (Attic)")
        lists.appliances.removeLast()
        XCTAssertEqual(lists.askSubject(id: "Attic", fallback: "the furnace"), "the furnace")
        let car = EntitySummary(id: "pilot", name: "The Honda", picture: nil, kind: "car", kindLabel: "Car",
                                entityType: .vehicle, year: 2019, make: "Honda", model: "Pilot")
        XCTAssertTrue(PageLinks.matches(car, query: "Pilot 2019"))
        XCTAssertEqual(car.linkName, "Honda Pilot (2019)")
        XCTAssertEqual(PageLinks.toggle("household", in: [car.id]), ["household"])
        XCTAssertEqual(PageLinks.toggle(car.id, in: ["household"]), [car.id])
        XCTAssertEqual(PageLinks.toggle(car.id, in: ["Attic", car.id]), ["Attic"])
        XCTAssertEqual(ApplianceKinds.places(for: "fridge").first, "Kitchen")
        XCTAssertEqual(ApplianceKinds.places(for: "washer").first, "Laundry room")
    }

    func testBoardLaterReconcilesPeopleAndMemberships() throws {
        let suite = "HouseholdTests." + UUID().uuidString
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        var lists = HomeLists.empty
        lists.people = [record("Sam", "adult"), record("Jo", "adult")]
        XCTAssertFalse(HouseholdArea.care.suggestions(in: lists).contains { $0.kind.id == "school" })
        lists.people.append(record("Eli", "child"))
        let items = HouseholdArea.care.suggestions(in: lists)
        let dentist = try XCTUnwrap(items.first { $0.kind.id == "dentist" && $0.subject == "Eli" })
        var practice = record("River Dental", "dentist")
        practice.jobs = [Job(id: "another", other: nil, otherName: "The Riveras", job: "other", jobLabel: nil)]
        lists.providers = [practice]
        var progress = HouseholdProgress()
        progress[dentist] = .later
        progress[items[0]] = .hidden
        progress.toggle(practice.id)
        let key = "home.review.riveras.sam.care"
        HouseholdReviews(defaults: defaults)[key] = progress
        let reviews = HouseholdReviews(defaults: defaults)
        XCTAssertEqual(reviews["home.review.riveras.jo.care"], HouseholdProgress())
        XCTAssertEqual(reviews["home.review.other.sam.care"], HouseholdProgress())
        let care = HouseholdAreaContent(.care, lists: lists, progress: reviews[key])
        XCTAssertEqual(care.suggestions.prefix(3).map(\.kind.id), ["doctor", "dentist", "school"])
        XCTAssertEqual(care.suggestions.first?.subject, "Jo")
        XCTAssertEqual(care.later.deferred, [dentist])
        XCTAssertEqual(care.hidden, [items[0]])
        let services = HouseholdAreaContent(.services, lists: lists, progress: progress)
        XCTAssertEqual(services.later.count, 1)
        XCTAssertEqual(HouseholdLater.groups([care, services]).map(\.count), [2])
        lists.providers[0].jobs?.append(Job(id: "visit", other: "Eli", otherName: "Eli", job: "dentist", jobLabel: "Dentist"))
        let refreshed = HouseholdAreaContent(.care, lists: lists, progress: reviews[key])
        XCTAssertEqual(refreshed.later.count, 1)
        XCTAssertEqual(refreshed.later.saved, refreshed.saved)
        let readOnly = HouseholdAreaContent(.care, lists: lists, progress: progress, canChange: false)
        XCTAssertEqual(readOnly.saved, refreshed.saved)
        XCTAssertTrue(readOnly.suggestions.isEmpty)
        XCTAssertEqual(readOnly.later.count, 0)
    }

    func testCustomItemNeedsOnlyItsNameAndKeepsOneBookmarkAcrossRooms() throws {
        let today = try XCTUnwrap(Day("2026-12-01"))
        var draft = AddDraft(root: .search)
        draft.start(HouseholdSuggestion.appliance(ApplianceKinds.other).action, direct: true)
        XCTAssertEqual(draft.stack, [.applianceReview])
        draft.appliance.name = "  "
        XCTAssertFalse(draft.canSave)
        XCTAssertNil(ApplianceSaving.fields(draft.appliance, today: today))
        draft.appliance.name = "  Sump pump "
        XCTAssertTrue(draft.canSave)
        XCTAssertNil(draft.appliance.location)
        let (item, extra) = try XCTUnwrap(ApplianceSaving.fields(draft.appliance, today: today))
        XCTAssertEqual(item.name, "Sump pump")
        XCTAssertTrue(extra.todos.isEmpty && extra.details.isEmpty)
        var lists = HomeLists.empty
        let pump = record("Sump pump", "other")
        var maker = record("Coffee maker", "other")
        maker.location = " Kitchen "
        lists.appliances = [maker, pump]
        XCTAssertEqual(lists.area(containing: maker.id, preferring: .kitchen), .kitchen)
        XCTAssertEqual(lists.area(containing: pump.id, preferring: .kitchen), .systems)
        XCTAssertEqual(HouseholdArea.kitchen.bookmarkArea(for: maker, in: lists), .systems)
        var marks = HouseholdProgress()
        marks.toggle(maker.id)
        for room in ["kitchen", "Kitchenette", "Garage", nil] {
            lists.appliances[0].location = room
            let kitchen = HouseholdAreaContent(.kitchen, lists: lists, progress: HouseholdProgress(), systemBookmarks: marks.revisit)
            let systems = HouseholdAreaContent(.systems, lists: lists, progress: marks)
            XCTAssertEqual(kitchen.saved.count, room == "kitchen" ? 1 : 0)
            XCTAssertEqual(systems.saved.count, 2)
            XCTAssertEqual(HouseholdLater.groups([kitchen, systems]).flatMap(\.saved).map(\.id), [maker.id])
        }
    }

    @MainActor
    func testKitchenAndHomeSystemsShareOneCustomApplianceBookmark() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let router = Router()
        router.place = .home
        router.homePath = [.householdArea(.kitchen)]
        let model = AddModel(start: .search)
        model.draft.start(HouseholdSuggestion.appliance(ApplianceKinds.other).action, direct: true)
        model.draft.appliance.location = "Kitchen"
        model.draft.appliance.name = "Coffee maker"
        XCTAssertEqual(HouseholdArea.customDestination(model.draft.appliance.location), "Find it in Kitchen and Home systems.")
        await model.planner.load(ApplianceInput.current(model.draft, in: store), in: store)
        await model.save(store: store, router: router)
        XCTAssertTrue(model.finished)
        XCTAssertEqual(router.homePath, [.householdArea(.kitchen)])
        let maker = try XCTUnwrap(store.householdContent(.kitchen).saved.first { $0.name == "Coffee maker" })
        let other = try XCTUnwrap(store.householdContent(.systems).saved.first { $0.id == maker.id })
        // Preview bookmarks persist across launches. Restore both areas even if the routing regresses.
        let keys = [HouseholdArea.kitchen, .systems].map { $0.reviewKey(store.status) + ".choices" }
        let previous = keys.map { UserDefaults.standard.data(forKey: $0) }
        defer {
            for (key, value) in zip(keys, previous) { UserDefaults.standard.set(value, forKey: key) }
        }
        let original = HouseholdLater.groups(store.householdAreas).flatMap(\.saved)
        store.toggleBookmark(maker, in: .kitchen)
        XCTAssertTrue(store.householdContent(.systems).later.saved.contains(other))
        let marked = HouseholdLater.groups(store.householdAreas).flatMap(\.saved)
        XCTAssertEqual(marked.filter { $0.id == maker.id }, [maker])
        store.toggleBookmark(other, in: .systems)
        XCTAssertFalse(store.householdContent(.kitchen).later.saved.contains(maker))
        XCTAssertEqual(HouseholdLater.groups(store.householdAreas).flatMap(\.saved), original)
    }

    func testUnknownAndUnresolvedCandidatesCannotOpenAnEditor() throws {
        var lists = HomeLists.empty
        lists.people = [record("Jo", "adult")]
        let reply = Data(#"""
        {"areas":{"care":{"visible":true,"rows":[],"suggestions":[
          {"action":"future","kind":"doctor"},
          {"action":"provider","kind":"unknown","subject":"Jo"},
          {"action":"provider","kind":"dentist","subject":"missing"},
          {"action":"provider","kind":"school","subject":"Jo"}
        ]}},"bookmark_areas":{},"filter_units":[]}
        """#.utf8)
        lists.guide = try CoreJSON.decoder.decode(HomeAreaGuide.self, from: reply)
        // Only the producer evaluates eligibility. The adapter still resolves
        // the target by ID and requires a registered action and kind.
        XCTAssertEqual(HouseholdArea.care.suggestions(in: lists).map(\.key), ["school.Jo"])
    }

    func testAreasUseActualSubjectsAndKeepUnlistedRecords() {
        var lists = HomeLists.empty
        XCTAssertFalse(HouseholdArea.pets.visible(in: lists))
        XCTAssertTrue(HouseholdArea.vehicles.visible(in: lists))
        lists.vehiclesList = "none"
        XCTAssertFalse(HouseholdArea.vehicles.visible(in: lists))
        lists.vehicles = [record("Bike", "bicycle")]
        lists.vehiclesList = "complete"
        XCTAssertTrue(HouseholdArea.vehicles.visible(in: lists))
        XCTAssertTrue(HouseholdArea.vehicles.suggestions(in: lists).isEmpty)
        lists.appliances = [record("The fridge", "fridge"), record("Inverter", "other")]
        lists.providers = [record("Acme", "other")]
        XCTAssertEqual(HouseholdArea.kitchen.records(in: lists).map(\.name), ["The fridge"])
        XCTAssertEqual(HouseholdArea.kitchen.suggestions(in: lists).map(\.kind.id), ["dishwasher", "oven"])
        XCTAssertEqual(HouseholdArea.systems.records(in: lists).map(\.name), ["Inverter"])
        XCTAssertEqual(HouseholdArea.services.records(in: lists).map(\.name), ["Acme"])
    }

    func testPetCareIsPerAnimalAndReusesAClinicAcrossJobs() {
        var lists = HomeLists.empty
        lists.animals = [record("Biscuit", "dog"), record("Pepper", "cat")]
        var clinic = record("Paws & Claws", "groomer")
        clinic.jobs = [Job(id: "visit", other: "Pepper", otherName: "Pepper", job: "vet", jobLabel: "Vet")]
        lists.providers = [clinic]
        XCTAssertTrue(HouseholdArea.pets.visible(in: lists))
        let suggestions = HouseholdArea.pets.suggestions(in: lists)
        let vets = suggestions.filter { $0.kind.id == "vet" }
        XCTAssertEqual(vets.map(\.label), ["Biscuit's vet"])
        guard case .catalog(let action, let subject) = vets.first?.route else { return XCTFail("missing vet") }
        var draft = AddDraft(root: .search)
        draft.start(action, subject: subject)
        XCTAssertEqual(draft.current, .helperWho)
        draft.chooseExisting(clinic.id, name: clinic.name)
        XCTAssertEqual(draft.current, .helperFor)
        guard case .uses(let provider, let entities, let job) = HelperSaving.call(draft.helper) else { return XCTFail("duplicated clinic") }
        XCTAssertEqual(provider, clinic.id)
        XCTAssertEqual(entities, ["Biscuit"])
        XCTAssertEqual(job, "vet")
        draft.toggle(.entity("Biscuit"))
        XCTAssertNil(HelperSaving.call(draft.helper, lists: lists))
    }

    func testUnlistedPediatricianSavesOnlyTheSelectedPatient() throws {
        var lists = HomeLists.empty
        lists.people = [record("Eli", "child"), record("Jo", "adult")]
        lists.animals = [record("Biscuit", "dog")]
        lists.vehicles = [record("The Honda", "car")]
        var draft = AddDraft(root: .search)
        draft.start(.profile(job: "doctor", focus: "pediatrician", company: nil), direct: true)
        draft.typed("River Pediatrics")
        XCTAssertEqual(draft.current, .helperFor)
        XCTAssertTrue(draft.canSave)
        let links = ProviderLinks(draft.helper, lists: lists)
        XCTAssertEqual(Set(links.faces.map(\.id)), Set(lists.people.map(\.id)))
        XCTAssertTrue(links.pending.isEmpty)
        draft.toggle(.entity("Eli"))
        guard case .add(let provider, let details) = HelperSaving.call(draft.helper, lists: lists) else {
            return XCTFail("Expected a new practice")
        }
        XCTAssertEqual(provider.name, "River Pediatrics")
        XCTAssertEqual(details.looksAfter, [NewUse(entity: "Eli", job: "doctor")])
    }

    func testChoosingASavedPracticeFromGeneralAddLinksNobodyByDefault() throws {
        var lists = HomeLists.empty
        lists.animals = [record("Biscuit", "dog"), record("Pepper", "cat")]
        lists.providers = [record("Paws & Claws", "vet")]
        var draft = AddDraft(root: .search)
        draft.start(.helper("vet"), direct: true)
        let clinic = try XCTUnwrap(ProviderCatalog.saved("vet", focus: nil, query: "", lists: lists).first)
        draft.chooseExisting(clinic.id, name: clinic.name)
        let initial = ProviderLinks(draft.helper, lists: lists)
        XCTAssertEqual(initial.faces, lists.animals)
        XCTAssertTrue(initial.pending.isEmpty)
        XCTAssertNil(HelperSaving.call(draft.helper, lists: lists))
        draft.toggle(.entity("Biscuit"))
        XCTAssertEqual(ProviderLinks(draft.helper, lists: lists).summary, "Vet for Biscuit")
        XCTAssertEqual(HelperSaving.call(draft.helper, lists: lists),
                       .uses(provider: clinic.id, entities: ["Biscuit"], job: "vet"))
    }

    func testPracticeLinksShowOnlyTheSelectedRoleAndNewSubjects() throws {
        var lists = HomeLists.empty
        lists.animals = [record("Biscuit", "dog"), record("Pepper", "cat")]
        var clinic = record("Paws & Claws", "vet")
        let vet = Job(id: "v", other: "Biscuit", otherName: "Biscuit", job: "vet", jobLabel: "Vet")
        let groomer = Job(id: "g", other: "Pepper", otherName: "Pepper", job: "groomer", jobLabel: "Groomer")
        clinic.jobs = [vet, groomer]
        lists.providers = [clinic]
        XCTAssertEqual(ProviderCatalog.saved("groomer", focus: nil, query: "paw", lists: lists), [clinic])
        XCTAssertEqual(HomeWords.unlinkLabel(vet), "Remove vet link")
        var d = AddDraft(root: .search)
        d.start(.helper("groomer"), subject: "Biscuit", direct: true)
        XCTAssertEqual(d.helper.question(in: lists), "Choose Biscuit's groomer")
        d.typed("Paws & Claws")
        XCTAssertEqual(AddDuplicates.find(d, lists: lists)?.id, clinic.id)
        d.go(to: .helperWho)
        d.chooseExisting(clinic.id, name: clinic.name)
        d.toggle(.entity("Pepper")) // another client already linked this pet
        let links = ProviderLinks(d.helper, lists: lists)
        XCTAssertEqual(links.linked, "Pepper")
        XCTAssertEqual(links.faces.map(\.name), ["Biscuit"])
        XCTAssertEqual(links.summary, "Groomer for Biscuit")
        XCTAssertFalse(links.offersHousehold)
        guard case .uses(_, let ids, let job) = HelperSaving.call(d.helper, lists: lists) else { return XCTFail() }
        XCTAssertEqual(ids, ["Biscuit"])
        XCTAssertEqual(job, "groomer")
        d.toggle(.entity("Biscuit"))
        XCTAssertNil(HelperSaving.call(d.helper, lists: lists))
        XCTAssertNil(HelperSaving.call(d.helper, lists: .empty))
    }

    @MainActor
    func testHealthInsuranceCanStartWithCompanyAndNoPolicyNumber() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let health = HouseholdSuggestion.coverage("health_insurance")
        XCTAssertTrue(HouseholdArea.insurance.suggestions(in: store.lists).contains(health))
        let router = Router()
        router.place = .home
        router.homePath = [.householdArea(.insurance)]
        let model = AddModel(start: .search)
        model.draft.start(health.action, direct: true)
        let companies = ProviderCatalog.bundled.suggestions(focus: model.draft.helper.focus, query: "")
        model.draft.typed(try XCTUnwrap(companies.first { $0 == "Aetna" }))
        XCTAssertTrue(model.draft.canSave)
        await model.save(store: store, router: router)
        XCTAssertTrue(model.finished)
        XCTAssertEqual(router.homePath, [.householdArea(.insurance)])
        XCTAssertFalse(HouseholdArea.insurance.suggestions(in: store.lists).contains(health))
        let company = try XCTUnwrap(store.householdContent(.insurance).saved.first { $0.name == "Aetna" })
        XCTAssertEqual(company.providerFocus?.id, "health_insurance")
        let today = store.today
        let page = try await store.read { try await $0.entityPage(company.id, today: today) }
        XCTAssertEqual(page.columns.first { $0.id == "account" }?.value, .null)
        XCTAssertTrue(page.looksAfter.isEmpty)
    }

    func testCompanyCanBeOpenedWithoutInferringAPolicy() {
        let company = record("Aetna", "insurer")
        var health = EntitySummary(id: "h", name: "Aetna", picture: nil, kind: "insurer", kindLabel: nil)
        health.providerFocus = Choice(id: "health_insurance", label: "Health insurance")
        var lists = HomeLists.empty
        lists.providers = [company, health]
        let matches = ProviderCatalog.saved("insurer", focus: "dental_insurance", query: "", lists: lists)
        XCTAssertEqual(matches, [company])
        XCTAssertTrue(ProviderCatalog.opensCompany(company, job: "insurer", focus: "dental_insurance"))
        var draft = AddDraft(root: .search)
        draft.start(.profile(job: "insurer", focus: "health_insurance", company: "Aetna"))
        XCTAssertEqual(AddDuplicates.find(draft, lists: lists)?.id, health.id)
        draft.helper.setFocus("dental_insurance")
        XCTAssertEqual(AddDuplicates.find(draft, lists: lists)?.id, company.id)
        XCTAssertEqual(HomeWords.linkLine("Insurer", other: health, fromProvider: false), "Insurer · Health insurance")
    }

    func testCoverageAndSpecialtyStayOptionalAndScoped() throws {
        let catalog = ProviderCatalog.bundled
        XCTAssertEqual(catalog.suggestions(focus: nil, query: "aet"), ["Aetna"])
        XCTAssertEqual(catalog.suggestions(focus: "home_insurance", query: "Aet"), [])
        XCTAssertEqual(catalog.suggestions(focus: nil, query: ""), [])
        let insurer = AddSearch.kinds("Aetna").first
        XCTAssertEqual(insurer?.action, .profile(job: "insurer", focus: nil, company: "Aetna"))
        XCTAssertEqual(AddSearch.kinds("pediatrician").map(\.action), [.profile(job: "doctor", focus: "pediatrician", company: nil)])
        XCTAssertEqual(AddSearch.kinds("orthodontist").map(\.action), [.profile(job: "dentist", focus: "orthodontist", company: nil)])
        var lists = HomeLists.empty
        lists.people = [record("Jo", "adult"), record("Eli", "child")]
        let suggestions = HouseholdArea.insurance.suggestions(in: lists)
        XCTAssertTrue(suggestions.contains(.coverage("health_insurance")))
        XCTAssertFalse(suggestions.contains(.coverage("car_insurance")))
        XCTAssertFalse(suggestions.contains(.coverage("pet_insurance")))
        lists.vehicles = [record("The Honda", "car"), record("Bike", "bicycle")]
        lists.animals = [record("Biscuit", "dog")]
        var health = record("Aetna", "insurer")
        health.providerFocus = Choice(id: "health_insurance", label: "Health insurance")
        lists.providers = [health]
        let remaining = HouseholdArea.insurance.suggestions(in: lists)
        XCTAssertFalse(remaining.contains(.coverage("health_insurance")))
        XCTAssertTrue(remaining.contains(.coverage("car_insurance")))
        XCTAssertTrue(remaining.contains(.coverage("pet_insurance")))
        XCTAssertEqual(ProviderCatalog.targets("insurer", focus: "car_insurance", lists: lists).map(\.name), ["The Honda"])
        XCTAssertEqual(ProviderCatalog.targets("doctor", focus: "pediatrician", lists: lists), lists.people)
        var draft = AddDraft(root: .search)
        draft.start(try XCTUnwrap(insurer).action)
        XCTAssertEqual(draft.current, .helperFor)
        XCTAssertTrue(draft.helper.profileDetails.isEmpty)
        draft.helper.setFocus("health_insurance")
        XCTAssertNotNil(AddDuplicates.find(draft, lists: lists))
        draft.toggle(.entity("Eli"))
        draft.helper.account = "RIV-1234"
        draft.helper.setFocus("dental_insurance")
        XCTAssertTrue(draft.helper.forWhom.isEmpty)
        XCTAssertNil(AddDuplicates.find(draft, lists: lists))
        guard case .add(_, let with) = HelperSaving.call(draft.helper) else { return XCTFail("missing policy") }
        XCTAssertEqual(with.details["coverage_type"], .text("dental_insurance"))
        XCTAssertTrue(draft.helper.account.isEmpty)
        draft.chooseDoes("doctor")
        XCTAssertNil(draft.helper.focus)
        XCTAssertTrue(draft.helper.profileDetails.isEmpty)
    }

    func testInsurerDoesNotAssumeCoverageOrAccount() {
        var draft = AddDraft(root: .search)
        draft.start(.helper("insurer"))
        draft.typed("Aetna")
        guard case .add(let company, let with) = HelperSaving.call(draft.helper) else { return XCTFail("company only") }
        XCTAssertEqual(company.name, "Aetna")
        XCTAssertTrue(with.looksAfter.isEmpty)
        guard case .provider(let fields) = company.fields else { return XCTFail("wrong type") }
        XCTAssertEqual(fields.account, .keep)
    }

    @MainActor
    func testMakeAloneSavesOnceAndBackNeverSaves() async throws {
        let runner = CapturingRunner()
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let model = AddModel(start: .search)
        model.draft.start(.vehicle(kind: "car", make: nil, model: nil))
        XCTAssertEqual(model.draft.current, .vehicleMake)
        model.draft.chooseMake("Honda")
        XCTAssertEqual(model.draft.current, .vehicleModel)
        model.draft.chooseModel("Pilot", body: .suv)
        model.reviewVehicle()
        model.draft.go(to: .vehicleMake)
        XCTAssertFalse(runner.names.contains("add_entity"))
        model.draft.chooseMake("Toyota")
        model.draft.go(to: .vehicleMake)
        model.draft.chooseMake("Honda")
        // The Riveras already have The Honda. Even a direct save must wait for confirmation.
        await model.save(store: store, router: Router())
        XCTAssertFalse(runner.names.contains("add_entity"))
        model.confirmedDuplicate = try XCTUnwrap(model.duplicate(in: store.lists)?.id)
        await model.save(store: store, router: Router())
        let adds = runner.commands.filter { $0["do"] as? String == "add_entity" }
        XCTAssertEqual(adds.count, 1)
        let fields = (adds.first?["entity"] as? [String: Any])?["fields"] as? [String: Any]
        XCTAssertEqual(fields?["make"] as? String, "Honda")
        XCTAssertNil(fields?["model"])
        XCTAssertNil(fields?["year"])
    }

    @MainActor
    func testModelSearchYearsAndDirectEdit() throws {
        var draft = AddDraft(root: .search)
        let action = try XCTUnwrap(AddSearch.kinds("Pilot").first?.action)
        draft.start(action)
        XCTAssertEqual(draft.current, .vehicleYear)
        XCTAssertEqual(draft.vehicle.make, "Honda")
        XCTAssertEqual(draft.vehicle.model, "Pilot")
        XCTAssertNil(draft.vehicle.year)
        let model = try XCTUnwrap(VehicleLists.bundled.model("car", make: "Honda", name: "Pilot"))
        let models = VehicleLists.bundled.models("car", make: " honda ")
        let ordered = VehicleLists.prioritized(models, current: nil, thisYear: 2026, year: 2020)
        XCTAssertTrue(ordered.prefix(8).contains(model))
        XCTAssertEqual(Set(ordered), Set(models))
        XCTAssertEqual(VehicleLists.prioritized(models, current: "Prelude", thisYear: 2026, year: 2020).first?.name, "Prelude")
        let years = VehicleYears.options(model, current: 1994, thisYear: 2026)
        XCTAssertEqual(years.first, 1994)
        XCTAssertTrue(years.contains(2022))
        XCTAssertNil(VehicleYears.typed("22"))
        XCTAssertEqual(VehicleYears.typed("1994"), 1994)
        XCTAssertEqual(HomeDetails.save(type: .vehicle, id: "year", value: .number(2022)),
                       .column(.vehicle(VehicleFields(year: .set(2022)))))
    }

    func testEnergyEquipmentCanStartWithOnlyTheKindAndCountsStayNumeric() throws {
        for (kind, query) in [("solar_panels", "solar array"), ("inverter", "microinverter"), ("home_battery", "powerwall")] {
            XCTAssertTrue(AddSearch.kinds(query).contains { $0.action == .appliance(kind: kind, brand: nil) })
            XCTAssertGreaterThanOrEqual(BrandLists.bundled.brands(kind).count, 10)
            var d = AddDraft(root: .search)
            d.start(.appliance(kind: kind, brand: nil))
            XCTAssertEqual(d.current, .applianceBrand)
            d.chooseBrand("")
            let (item, with) = try XCTUnwrap(ApplianceSaving.fields(d.appliance, today: try XCTUnwrap(Day("2026-12-01"))))
            XCTAssertEqual(item.name, ApplianceKinds.named(kind))
            XCTAssertTrue(with.details.isEmpty && with.todos.isEmpty)
        }
        let control = HomeDetailControl.of(kind: "number", id: "panel_count")
        let count = control.enteredText("24")
        XCTAssertEqual(count.fieldText, "24")
        XCTAssertEqual(HomeDetails.save(type: .appliance, id: "panel_count", value: count),
                       .typed(key: "panel_count", value: .number(24)))
        XCTAssertEqual(control.enteredText(""), .clear)
    }

    func testBatteryCanBeSavedAfterClearingItsCapacity() throws {
        let day = try XCTUnwrap(Day("2026-12-16"))
        var draft = AddDraft(root: .search)
        draft.start(.appliance(kind: "home_battery", brand: "Tesla"))
        XCTAssertEqual(draft.current, .applianceReview)
        let capacity = try XCTUnwrap(EnergyField.storage.choices.first { $0.label == "13.5 kWh" })
        draft.appliance.energy[.storage] = capacity.id
        let (_, chosen) = try XCTUnwrap(ApplianceSaving.fields(draft.appliance, today: day))
        XCTAssertEqual(chosen.details, ["storage_capacity": .text("13.5")])
        draft.appliance.energy[.storage] = ""
        XCTAssertTrue(draft.canSave)
        let (battery, cleared) = try XCTUnwrap(ApplianceSaving.fields(draft.appliance, today: day))
        XCTAssertEqual(battery.name, "The home battery")
        XCTAssertTrue(cleared.details.isEmpty)
    }

    func testEnergyChoicesSurviveBackAndStayWithTheirKind() throws {
        let day = try XCTUnwrap(Day("2026-12-16"))
        var d = AddDraft(root: .applianceKind)
        d.chooseApplianceKind("solar_panels")
        d.chooseBrand("")
        XCTAssertEqual(d.current, .applianceReview)
        for bad in ["0", "-1", "2.5", "ten", "9223372036854775808"] {
            d.appliance.energy[.panels] = bad
            XCTAssertFalse(d.canSave)
            XCTAssertNil(ApplianceSaving.fields(d.appliance, today: day))
        }
        d.appliance.energy[.panels] = " 24 "
        d.appliance.energy[.power] = "7,25"
        d.go(to: .applianceBrand)
        d.chooseBrand("Canadian Solar")
        let with = try XCTUnwrap(ApplianceSaving.fields(d.appliance, today: day)).1
        XCTAssertEqual(with.details, ["panel_count": .number(24), "system_size": .text("7,25")])
        XCTAssertTrue(with.todos.isEmpty)
        d.go(to: .applianceBrand)
        d.chooseBrand("JA Solar")
        XCTAssertEqual(d.appliance.brand, "JA Solar")
        XCTAssertEqual(ApplianceSaving.fields(d.appliance, today: day)?.1.details, with.details)
        d.appliance.energy[.power] = ""
        XCTAssertTrue(d.canSave)
        XCTAssertEqual(ApplianceSaving.fields(d.appliance, today: day)?.1.details, ["panel_count": .number(24)])
        d.go(to: .applianceKind)
        d.chooseApplianceKind("inverter")
        d.chooseBrand("")
        XCTAssertEqual(d.appliance.energy[.panels], "")
        d.appliance.energy[.inverter] = "microinverter"
        XCTAssertEqual(ApplianceSaving.fields(d.appliance, today: day)?.1.details, ["inverter_type": .text("microinverter")])
        d.appliance.energy[.inverter] = ""
        d.appliance.energy[.app] = " River "
        XCTAssertEqual(ApplianceSaving.fields(d.appliance, today: day)?.1.details, ["monitoring_app": .text("River")])
        XCTAssertEqual(EnergyField.storage.choices.first?.label, "5 kWh")
        XCTAssertEqual(EnergyField.power.choices.first?.label, "4 kW")
        XCTAssertEqual(EnergyField.panels.editValue(" 24 "), .number(24))
        XCTAssertEqual(EnergyField.panels.editValue(""), .clear)
        XCTAssertTrue(EnergyField.invalidCount(EnergyField.panels.editValue("2.5").fieldText))
        XCTAssertEqual(EnergyField.inverter.editValue("hybrid"), .word("hybrid"))
        XCTAssertEqual(EnergyField.inverter.editText(.word("other")), "other")
    }

    func testWaterFilterIsOptionalAndDoesNotScheduleAnything() throws {
        var d = AddDraft(root: .search)
        d.start(.appliance(kind: "fridge", brand: nil))
        XCTAssertEqual(d.current, .applianceBrand)
        d.chooseBrand("LG")
        let today = try XCTUnwrap(Day(year: 2026, month: 10, day: 1))
        XCTAssertTrue(try XCTUnwrap(ApplianceSaving.fields(d.appliance, today: today)).1.details.isEmpty)
        d.appliance.waterFilter = true
        d.appliance.waterFilterModel = " RV-104 "
        let (_, with) = try XCTUnwrap(ApplianceSaving.fields(d.appliance, today: today))
        XCTAssertEqual(with.details["water_filter_model"], .text("RV-104"))
        XCTAssertTrue(with.todos.isEmpty)
        XCTAssertEqual(with.details["has_water_filter"], .bool(true))
        d.appliance.remindAboutFilter = true
        XCTAssertEqual(d.appliance.filterMonths, 6)
        d.appliance.filterMonths = 4
        d.appliance.filterChange = .oneToThree
        XCTAssertFalse(d.said(names: [:], on: .applianceRemind).contains { $0.step == .applianceRemind })
        XCTAssertTrue(d.said(names: [:], on: .applianceReview).contains { $0.words == "Water filter RV-104" })
        let review = try exampleAppliance(d.appliance, today: today, [(.waterFilter, "2026-12-01", "P4M")])
        XCTAssertEqual(review.input.choices, ApplianceChoices(today: today, last: .oneToThree, filterMonths: 4))
        let todo = try XCTUnwrap(review.addition(d.appliance, today: today, id: "fridge")?.1.todos.first)
        guard case .repeats(let every, let due) = todo.timing else { return XCTFail("missing reminder") }
        XCTAssertEqual(every.description, "P4M")
        XCTAssertEqual(due, Day("2026-12-01"))
        XCTAssertEqual(todo.note, "Filter: RV-104")
        d.appliance.remindAboutFilter = false
        XCTAssertNil(ApplianceSaving.choices(d.appliance, today: today).last)
        XCTAssertEqual(d.appliance.filterPart, "RV-104")
        d.appliance.remindAboutFilter = true
        d.appliance.waterFilter = false
        let absent = try XCTUnwrap(ApplianceSaving.fields(d.appliance, today: today)).1
        XCTAssertEqual(absent.details, ["has_water_filter": .bool(false)])
        XCTAssertTrue(absent.todos.isEmpty)
        d.appliance.waterFilter = true
        XCTAssertNil(d.appliance.filterPart)
        XCTAssertFalse(d.appliance.remindAboutFilter)
        d.chooseApplianceKind("furnace")
        XCTAssertEqual(d.appliance.filterMonths, 3)
        XCTAssertNil(d.appliance.waterFilter)
        d.appliance.remindAboutFilter = true
        d.appliance.filterMonths = 1
        d.appliance.filterChange = .thisMonth
        let endOfMonth = try XCTUnwrap(Day("2027-01-31"))
        let air = try exampleAppliance(d.appliance, today: endOfMonth, [(.airFilter, "2027-02-28", "P1M")])
        XCTAssertEqual(air.input.choices.last, .thisMonth)
        let next = try XCTUnwrap(air.lines.first)
        XCTAssertTrue(next.line.hasPrefix("Once a month"))
        guard case .repeats(let interval, let first) = next.todo.timing else { return XCTFail("missing reminder") }
        XCTAssertEqual(interval.description, "P1M")
        XCTAssertEqual(first, Day("2027-02-28"))
        XCTAssertEqual(AddSearch.kinds("air filter").first?.action, .airFilter)
        XCTAssertEqual(HomeDetails.save(type: .appliance, id: "filter_size", value: .text("16 × 25 × 1")),
                       .typed(key: "filter_size", value: .text("16 × 25 × 1")))
    }
}
