import UIKit
import XCTest
@testable import Homefellow

/// Let the mounted shell react to changes from the store. Calling the router's
/// cleanup methods directly would miss a detached or mis-keyed SwiftUI observer.
@MainActor
final class HouseholdRouteMountedTests: XCTestCase {
    #if DEBUG
    func testBackFromPracticeRestoresSearchUntilHouseholdIsReselected() async throws {
        let previousSearch = HomeDebug.search
        let opened = PageWarming.personOpened
        defer {
            HomeDebug.search = previousSearch
            PageWarming.personOpened = opened
        }
        try await MountedScreen.withTabs(width: 390, compact: true, prepare: { _, router in
            router.go(to: "home-search")
        }) { screen in
            let router = screen.router
            let clinic = try XCTUnwrap(screen.store.lists.providers.first { $0.kind == "vet" })
            let cached = PageReadAhead.page(clinic.id)
            PageReadAhead.remove([clinic.id])
            defer {
                if let cached { PageReadAhead.keep(cached) }
                else { PageReadAhead.remove([clinic.id]) }
            }
            @MainActor func searchVisible() -> Bool {
                screen.editor(text: "the vet", requireHit: true) is UISearchTextField
            }
            try await screen.wait(for: "Initial Household query missing", searchVisible)
            XCTAssertNil(HomeDebug.search, "Back must restore the field without replaying the launch request")
            router.open(clinic.id)
            try await screen.wait(for: "Practice never replaced the search") {
                !searchVisible() && PageReadAhead.page(clinic.id)?.name == clinic.name
            }
            XCTAssertEqual(router.homePath, [.page(clinic.id)])
            router.stack(.home).wrappedValue = []
            try await screen.wait(for: "Back lost the Household query", searchVisible)
            router.tapTab(.home)
            try await screen.wait(for: "Reselecting Household kept the previous query") {
                screen.editor(text: "the vet") == nil
            }
        }
    }
    #endif

    func testUndoRefreshesTheLinkedFurnaceAndKeepsTheAreaUnderIt() async throws {
        let opened = PageWarming.personOpened
        defer { PageWarming.personOpened = opened }
        try await MountedScreen.withTabs(width: 390, compact: true, prepare: { store, router in
            let furnace = try await Self.addFurnace(in: store)
            let provider = try await store.change { core in
                let job = "heating_and_cooling"
                let helper = NewEntity(name: "River Heating", fields: .provider(ProviderFields(does: .set(job))))
                return try await core.addEntity(helper, with: AddedWith(looksAfter: [NewUse(entity: furnace.id, job: job)]))
            }
            let today = store.today
            let page = try await store.read { try await $0.entityPage(provider.id, today: today) }
            PageReadAhead.keep(page)
            router.place = .home
            router.homePath = [.householdArea(.systems), .page(provider.id), .page(furnace.id)]
            router.askPath = [.page(furnace.id), .page(provider.id)]
            let entry = try XCTUnwrap(provider.entry)
            router.show("Added River Heating", undo: AddModel.undoing(entry, store: store, router: router))
        }) { screen in
            let router = screen.router
            let undo = try XCTUnwrap(router.note?.undo)
            router.note = nil
            let furnace = try XCTUnwrap(screen.store.lists.appliances.first { $0.kind == "furnace" })
            let provider = try XCTUnwrap(screen.store.lists.providers.first { $0.name == "River Heating" })
            defer { PageReadAhead.remove([furnace.id, provider.id]) }
            // Home reads ahead for providers but never for appliances. This
            // furnace can only enter the cache through the mounted detail.
            try await screen.wait(for: "Furnace never loaded its heating provider") {
                PageReadAhead.page(furnace.id)?.providers.map(\.other) == [provider.id]
            }
            XCTAssertNotNil(PageReadAhead.page(provider.id))
            await undo()
            try await screen.wait(for: "Undo left stale links or lost the current furnace") {
                PageReadAhead.page(furnace.id)?.providers.isEmpty == true &&
                    router.homePath == [.householdArea(.systems), .page(furnace.id)]
            }
            XCTAssertNil(PageReadAhead.page(provider.id))
            XCTAssertEqual(router.askPath, [.page(furnace.id)])
            XCTAssertNil(screen.store.entity(provider.id))
        }
    }

    func testChangingDevicePersonDropsCachedDetailAndHistoryAcrossTabs() async throws {
        let opened = PageWarming.personOpened
        defer { PageWarming.personOpened = opened }
        try await MountedScreen.withTabs(width: 820, compact: false, prepare: { store, router in
            let furnace = try await Self.addFurnace(in: store)
            router.place = .home
            router.homePath = [.householdArea(.systems), .page(furnace.id)]
            router.todayPath = [.todos(TodosRoute()), .page(furnace.id)]
        }) { screen in
            let store = screen.store
            let furnace = try XCTUnwrap(store.lists.appliances.first { $0.kind == "furnace" })
            defer { PageReadAhead.remove([furnace.id]) }
            try await screen.wait(for: "Appliance detail did not load") {
                PageReadAhead.page(furnace.id) != nil
            }
            let other = try XCTUnwrap(store.lists.people.first { $0.name == "Jo" })
            XCTAssertNotEqual(store.me, other.id)
            _ = try await Joining.answer(store: store, person: other.id, name: nil, change: true)
            await store.refresh()
            XCTAssertEqual(store.me, other.id)
            try await screen.wait(for: "Previous user's Household history survived") {
                screen.router.homePath.isEmpty
            }
            XCTAssertEqual(screen.router.todayPath, [.todos(TodosRoute())])
            XCTAssertNil(PageReadAhead.page(furnace.id))
            XCTAssertNotNil(store.entity(furnace.id), "The record still belongs to this household")
        }
    }

    private static func addFurnace(in store: HomeStore) async throws -> Done {
        try await store.change {
            try await $0.addEntity(NewEntity(name: "The furnace", fields: .appliance(ApplianceFields(kind: .set("furnace")))))
        }
    }
}
