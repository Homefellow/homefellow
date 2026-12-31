import XCTest
@testable import Homefellow

/// Run the same save and navigation code on both sizes. The UI tests cover
/// the phone keyboard, the iPad popover and the physical Back and Undo taps.
@MainActor
final class HouseholdJourneyTests: XCTestCase {
    private func open(_ area: HouseholdArea) async -> (HomeStore, Router) {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let router = Router()
        router.place = .home
        router.homePath = [.householdArea(area)]
        return (store, router)
    }

    func testSavingJustACompanyLeavesCoverageOpenOnReturn() async throws {
        let (store, router) = await open(.insurance)
        let model = AddModel(start: .search)
        let result = try XCTUnwrap(AddSearch.kinds("Aetna").first)
        model.draft.start(result.action, direct: true)
        await model.save(store: store, router: router)
        XCTAssertTrue(model.finished)
        XCTAssertEqual(router.homePath, [.householdArea(.insurance)])
        let company = try XCTUnwrap(store.householdContent(.insurance).saved.first { $0.name == "Aetna" })
        XCTAssertNil(company.providerFocus)
        let health = HouseholdSuggestion.coverage("health_insurance")
        XCTAssertTrue(HouseholdArea.insurance.suggestions(in: store.lists).contains(health))
        let matches = ProviderCatalog.saved("insurer", focus: "health_insurance", query: "Aetna", lists: store.lists)
        XCTAssertEqual(matches.map(\.id), [company.id])
        XCTAssertTrue(ProviderCatalog.opensCompany(company, job: "insurer", focus: "health_insurance"))
        let today = store.today
        let page = try await store.read { try await $0.entityPage(company.id, today: today) }
        XCTAssertEqual(page.columns.first { $0.id == "account" }?.value, .null)
        XCTAssertTrue(page.looksAfter.isEmpty)
        let undo = try XCTUnwrap(router.note?.undo)
        await undo()
        XCTAssertFalse(store.lists.providers.contains { $0.id == company.id })
        XCTAssertTrue(HouseholdArea.insurance.suggestions(in: store.lists).contains(health))
    }

    func testLinkingAnExistingVetUpdatesBothPagesWithoutAddingAClinic() async throws {
        let (store, router) = await open(.pets)
        let clinic = try XCTUnwrap(store.lists.providers.first { $0.name == "Paws & Claws" })
        let pet = try XCTUnwrap(store.lists.animals.first { $0.name == "Biscuit" })
        let prompt = try XCTUnwrap(HouseholdArea.pets.suggestions(in: store.lists).first {
            $0.kind.id == "vet" && $0.subject == pet.id
        })
        let initialIDs = Set(store.lists.providers.map(\.id))
        let model = AddModel(start: .search)
        model.draft.start(prompt.action, subject: prompt.subject, direct: true)
        model.draft.chooseExisting(clinic.id, name: clinic.name)
        await model.save(store: store, router: router)
        XCTAssertTrue(model.finished)
        XCTAssertEqual(router.homePath, [.householdArea(.pets)])
        XCTAssertEqual(Set(store.lists.providers.map(\.id)), initialIDs)
        XCTAssertFalse(HouseholdArea.pets.suggestions(in: store.lists).contains(prompt))
        let today = store.today
        let practice = try await store.read { try await $0.entityPage(clinic.id, today: today) }
        let patient = try await store.read { try await $0.entityPage(pet.id, today: today) }
        let links = practice.looksAfter.filter { $0.job == "vet" }
        XCTAssertEqual(links.map(\.other), [pet.id])
        XCTAssertEqual(patient.providers.filter { $0.job == "vet" }.map(\.other), [clinic.id])
    }

    func testNameOnlyKitchenAdditionOpensWithoutLosingItsOrigin() async throws {
        let (store, router) = await open(.kitchen)
        let model = AddModel(start: .search)
        model.draft.start(HouseholdSuggestion.appliance(ApplianceKinds.other).action, direct: true)
        model.draft.appliance.name = "Sump pump"
        await model.planner.load(ApplianceInput.current(model.draft, in: store), in: store)
        await model.save(store: store, router: router)
        XCTAssertTrue(model.finished)
        XCTAssertEqual(router.homePath, [.householdArea(.kitchen)])
        let pump = try XCTUnwrap(store.householdContent(.systems).saved.first { $0.name == "Sump pump" })
        XCTAssertFalse(store.householdContent(.kitchen).saved.contains { $0.id == pump.id })
        let open = try XCTUnwrap(router.note?.go)
        open.run()
        XCTAssertEqual(router.homePath, [.householdArea(.kitchen), .page(pump.id)])
    }
}
