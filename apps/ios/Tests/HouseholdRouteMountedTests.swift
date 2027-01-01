import UIKit
import XCTest
@testable import Homefellow

/// Let the mounted shell react to changes from the store. Calling the router's
/// cleanup methods directly would miss a detached or mis-keyed SwiftUI observer.
@MainActor
final class HouseholdRouteMountedTests: XCTestCase {
    #if DEBUG
    func testBackToSearchCanResumeOrDiscardOnlyTheChangedDraft() async throws {
        let compact = UIDevice.current.userInterfaceIdiom != .pad
        try await MountedScreen.withPreview("add-search-pilot", compact: compact) { screen in
            @MainActor func openPilot() async throws {
                try await screen.wait(for: "Missing Pilot in the search results") {
                    screen.visibleRow(screen.button(prefix: "Honda Pilot")) && screen.button("Discard") == nil
                }
                let pilot = try XCTUnwrap(screen.button(prefix: "Honda Pilot"))
                XCTAssertTrue(pilot.accessibilityActivate())
                try await screen.wait(for: "New Pilot draft already has a year") {
                    screen.button("2022")?.accessibilityTraits.contains(.selected) == false
                }
            }
            try await openPilot()
            try await screen.activate("2022")
            try await screen.wait(for: "Selecting 2022 did not open Review") {
                screen.control(UINavigationBar.self) { $0.topItem?.title == "Review" } != nil
            }
            try screen.back()
            for action in ["Keep editing", "Discard"] {
                try await screen.wait(for: "Lost the year while editing") {
                    screen.button("2022")?.accessibilityTraits.contains(.selected) == true
                }
                try screen.back()
                try await screen.activate(action)
            }
            try await openPilot()
            try screen.back()
            try await screen.wait(for: "Back from an untouched draft must return to search without a prompt") {
                screen.visibleRow(screen.button(prefix: "Honda Pilot")) && screen.button("Discard") == nil
            }
        }
    }

    func testSearchShowsSavedPracticeBeforeNewAndClearsItOnEdit() async throws {
        try await MountedScreen.withPreview("add-search-vet", compact: true) { screen in
            @MainActor func savedPractice() -> NSObject? {
                screen.element {
                    $0.accessibilityTraits.contains(.button) &&
                        $0.accessibilityLabel?.contains("Paws & Claws") == true &&
                        $0.accessibilityLabel?.contains("Already here") == true
                }
            }
            try await screen.wait(for: "Vet search did not offer both saved and new practices") {
                screen.editor(text: "vet", requireHit: true) is UISearchTextField &&
                    savedPractice() != nil && screen.button(prefix: "Vet,") != nil
            }
            let saved = try XCTUnwrap(savedPractice())
            let new = try XCTUnwrap(screen.button(prefix: "Vet,"))
            XCTAssertLessThan(saved.accessibilityFrame.minY, new.accessibilityFrame.minY)
            let field = try XCTUnwrap(screen.editor(text: "vet") as? UISearchTextField)
            XCTAssertTrue(field.becomeFirstResponder())
            defer { field.resignFirstResponder() }
            field.selectedTextRange = field.textRange(from: field.endOfDocument, to: field.endOfDocument)
            field.insertText("erinarian")
            // Both spellings return the same practice. The shortcut includes the
            // query, so the old result cannot satisfy this wait during debounce.
            try await screen.wait(for: "The longer search lost the saved practice") {
                field.text == "veterinarian" && savedPractice() != nil &&
                    screen.button(prefix: "Search Apple Maps for “veterinarian”") != nil
            }
            field.insertText("xyz")
            try await screen.wait(for: "A changed query left the saved practice on screen") {
                field.text == "veterinarianxyz" && savedPractice() == nil && screen.element {
                    $0.accessibilityTraits.contains(.button) && $0.accessibilityLabel?.contains("veterinarianxyz") == true &&
                        $0.accessibilityLabel?.contains("at home") == true
                } != nil
            }
        }
    }

    func testBothChildrenShowTheSamePracticeAndReturnThroughTheVisitedPages() async throws {
        try await MountedScreen.withPreview("page-eli", compact: false) { screen in
            let lists = screen.store.lists
            let eli = try XCTUnwrap(lists.people.first { $0.name == "Eli" })
            let nora = try XCTUnwrap(lists.people.first { $0.name == "Nora" })
            let dentist = try XCTUnwrap(lists.providers.first { $0.name == "River Dental" })
            @MainActor func practice() -> NSObject? {
                screen.element {
                    $0.accessibilityTraits.contains(.button) &&
                        $0.accessibilityLabel?.contains("River Dental") == true &&
                        $0.accessibilityLabel?.contains("555-0113") == true
                }
            }
            @MainActor func onPracticePage() -> Bool {
                screen.router.homePath == [.page(eli.id), .page(dentist.id)] &&
                    screen.button(prefix: "Nora,") != nil
            }
            try await screen.wait(for: "Eli’s practice or phone is missing") {
                screen.router.homePath == [.page(eli.id)] && practice() != nil &&
                    (UIDevice.current.userInterfaceIdiom != .pad || screen.visibleRow(practice()))
            }
            let link = try XCTUnwrap(practice())
            XCTAssertTrue(link.accessibilityLabel?.localizedCaseInsensitiveContains("dentist") == true)
            XCTAssertTrue(link.accessibilityActivate())
            try await screen.wait(for: "The practice did not link to Nora", onPracticePage)
            XCTAssertNotNil(screen.element {
                $0.accessibilityTraits.contains(.button) && $0.accessibilityLabel?.contains("555-0114") == true
            })
            let child = try XCTUnwrap(screen.button(prefix: "Nora,"))
            XCTAssertTrue(child.accessibilityActivate())
            try await screen.wait(for: "Nora’s page lost the family dentist") {
                screen.router.homePath == [.page(eli.id), .page(dentist.id), .page(nora.id)] && practice() != nil
            }
            try screen.back()
            try await screen.wait(for: "Back skipped the practice", onPracticePage)
            try screen.back()
            try await screen.wait(for: "Back lost Eli’s page") {
                screen.router.homePath == [.page(eli.id)] && practice() != nil &&
                    screen.element { $0.accessibilityLabel == "Eli" && !$0.accessibilityTraits.contains(.button) } != nil
            }
        }
    }

    func testAskFromAnItemOffersRecordQuestionsUntilTheChipIsRemoved() async throws {
        try await MountedScreen.withPreview("page-furnace", compact: true) { screen in
            try await screen.activate("Ask about the furnace")
            let chip = "About Carrier furnace (Basement)"
            let details = "What details have we saved?"
            let general = "What's on this weekend?"
            try await screen.wait(for: "Record questions missing for the selected furnace") {
                screen.button(chip) != nil && screen.button(details) != nil
            }
            XCTAssertNil(screen.button(general))
            try await screen.activate(chip)
            try await screen.wait(for: "Removing the subject did not restore household questions") {
                screen.button(chip) == nil && screen.button(details) == nil && screen.button(general) != nil
            }
        }
    }

    func testSavedVehicleReturnsToItsAreaAndKeepsBookmark() async throws {
        let compact = UIDevice.current.userInterfaceIdiom != .pad
        try await MountedScreen.withPreview("home", compact: compact) { screen in
            let honda = try XCTUnwrap(screen.store.lists.vehicles.first { $0.name == "The Honda" })
            let key = HouseholdArea.vehicles.reviewKey(screen.store.status) + ".choices"
            let prior = UserDefaults.standard.data(forKey: key)
            defer { UserDefaults.standard.set(prior, forKey: key) }
            let mark = "Revisit The Honda later"
            let remove = "Remove The Honda from Later"
            let open = "Open The Honda"
            @MainActor func visitVehicles() async throws {
                try await screen.wait(for: "Missing Vehicles tile") {
                    screen.router.homePath.isEmpty && screen.button(prefix: "Vehicles") != nil
                }
                let tile = try XCTUnwrap(screen.button(prefix: "Vehicles"))
                XCTAssertTrue(tile.accessibilityActivate())
                try await screen.wait(for: "Vehicles did not show the saved Honda") {
                    screen.router.homePath == [.householdArea(.vehicles)] && screen.button(prefix: "The Honda") != nil
                }
            }

            try await visitVehicles()
            if screen.button(remove) != nil { try await screen.activate(remove) }
            try await screen.activate(mark)
            try await screen.wait(for: "Bookmark did not update in Vehicles") { screen.button(remove) != nil }
            XCTAssertNil(screen.button(open))
            let row = try XCTUnwrap(screen.button(prefix: "The Honda"))
            XCTAssertTrue(row.accessibilityActivate())
            try await screen.wait(for: "The Honda did not open from Vehicles") {
                screen.router.homePath == [.householdArea(.vehicles), .page(honda.id)] && screen.button("Edit") != nil
            }
            try screen.back()
            try await screen.wait(for: "Back lost the bookmark in Vehicles") {
                screen.button(remove) != nil && screen.control(UINavigationBar.self) { $0.topItem?.title == "Vehicles" } != nil
            }
            try screen.back()
            try await screen.wait(for: "Bookmark missing from the board") {
                screen.router.homePath.isEmpty && screen.visibleRow(screen.button(prefix: "Later ("))
            }
            let later = try XCTUnwrap(screen.button(prefix: "Later ("))
            XCTAssertTrue(later.accessibilityActivate())
            try await screen.activate(open)
            try await screen.wait(for: "Later did not open the saved vehicle directly") {
                screen.router.homePath == [.page(honda.id)] && screen.button("Edit") != nil
            }
            try screen.back()
            try await visitVehicles()
            try await screen.activate(remove)
            try await screen.wait(for: "Removing the bookmark left the Honda in Later") {
                screen.button(mark) != nil && !screen.store.householdContent(.vehicles).later.saved.contains { $0.id == honda.id }
            }
        }
    }

    func testRelatedPageLoopAndCanceledEditReturnToOriginalSearch() async throws {
        try await MountedScreen.withPreview("home-search-furnace", compact: false) { screen in
            let furnace = try XCTUnwrap(screen.store.lists.appliances.first { $0.location == "Basement" })
            let provider = try XCTUnwrap(screen.store.lists.providers.first { $0.name == "River Heating" })
            @MainActor func button(containing text: String) -> NSObject? {
                screen.element {
                    $0.accessibilityTraits.contains(.button) && $0.accessibilityLabel?.contains(text) == true
                }
            }
            // A tablet-sized host can extend outside a phone simulator’s window.
            let tablet = UIDevice.current.userInterfaceIdiom == .pad
            @MainActor func originalSearch() -> Bool {
                guard let result = button(containing: "Basement filter") else { return false }
                return screen.router.homePath.isEmpty &&
                    screen.editor(text: "basement filter", requireHit: tablet) is UISearchTextField &&
                    (!tablet || screen.visibleRow(result))
            }
            @MainActor func onFurnace() -> Bool {
                screen.router.homePath == [.page(furnace.id)] && screen.button("16 × 25 × 1") != nil
            }
            try await screen.wait(for: "Furnace missing from Household search", originalSearch)
            let result = try XCTUnwrap(button(containing: "Basement filter"))
            XCTAssertTrue(result.accessibilityActivate())
            try await screen.wait(for: "Search did not open the furnace with its heating provider") {
                onFurnace() && screen.button(prefix: "River Heating") != nil
            }
            let heating = try XCTUnwrap(screen.button(prefix: "River Heating"))
            XCTAssertTrue(heating.accessibilityActivate())
            try await screen.wait(for: "River Heating did not show its linked furnace") {
                screen.router.homePath == [.page(furnace.id), .page(provider.id)] && screen.button(prefix: "The furnace,") != nil
            }
            let phone = try XCTUnwrap(button(containing: "555-0101"))
            let email = try XCTUnwrap(button(containing: "service@example.org"))
            let link = try XCTUnwrap(screen.button(prefix: "The furnace,"))
            XCTAssertLessThan(phone.accessibilityFrame.minY, email.accessibilityFrame.minY)
            XCTAssertLessThan(email.accessibilityFrame.minY, link.accessibilityFrame.minY)
            try await screen.activate("Edit")
            // The search controller also offers Cancel while the sheet opens.
            try await screen.wait(for: "The provider editor did not appear") {
                screen.editor(text: provider.name) != nil &&
                    screen.control(UINavigationBar.self) { $0.topItem?.title == "Edit" } != nil
            }
            try await screen.activate("Cancel")
            try await screen.wait(for: "Cancel lost the link to the furnace") {
                screen.button(prefix: "The furnace,") != nil
            }
            let restored = try XCTUnwrap(screen.button(prefix: "The furnace,"))
            XCTAssertTrue(restored.accessibilityActivate())
            try await screen.wait(for: "Returning to the furnace duplicated the page", onFurnace)
            try screen.back()
            try await screen.wait(for: "Back lost the query or result after canceling the edit", originalSearch)
        }
    }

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
            @MainActor func resultsVisible() -> Bool {
                router.homePath.isEmpty && searchVisible() && screen.button(prefix: clinic.name) != nil
            }
            try await screen.wait(for: "Initial Household query or practice missing", resultsVisible)
            XCTAssertNil(HomeDebug.search, "Back must restore the field without replaying the launch request")
            let result = try XCTUnwrap(screen.button(prefix: clinic.name))
            XCTAssertTrue(result.accessibilityActivate())
            // Read-ahead can cache the practice before SwiftUI finishes
            // pushing it. Wait for the detail controls before going back.
            try await screen.wait(for: "Practice never replaced the search") {
                router.homePath == [.page(clinic.id)] && !searchVisible() &&
                    PageReadAhead.page(clinic.id)?.name == clinic.name && screen.button("Edit") != nil &&
                    screen.control(UINavigationBar.self) { $0.backItem != nil } != nil
            }
            try screen.back()
            try await screen.wait(for: "Back lost the Household query or practice", resultsVisible)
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
            try await store.changeApp(.lists, enabled: true)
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
            // Return took the words out of the old editor but its save has yet to run.
            let before = try await store.read { try await $0.familyList(nil) }
            let previous = store.listDraft(before.id)
            previous.text = "Surprise party candles"
            let pending = try XCTUnwrap(previous.take())
            _ = try await Joining.answer(store: store, person: other.id, name: nil, change: true)
            await store.refresh()
            XCTAssertEqual(store.me, other.id)
            try await screen.wait(for: "Previous user's Household history survived") {
                screen.router.homePath.isEmpty
            }
            XCTAssertEqual(screen.router.todayPath, [.todos(TodosRoute())])
            XCTAssertNil(PageReadAhead.page(furnace.id))
            XCTAssertNotNil(store.entity(furnace.id), "The record still belongs to this household")

            let current = store.listDraft(before.id)
            current.text = "Picnic rolls"
            do {
                try await store.saveItem(pending, from: previous)
                XCTFail("A stale editor saved under the new person's name")
            } catch is CancellationError {}
            XCTAssertEqual(current.text, "Picnic rolls")
            XCTAssertTrue(current.unsent.isEmpty)
            let fresh = try XCTUnwrap(current.take())
            try await store.saveItem(fresh, from: current)
            let after = try await store.read { try await $0.familyList(before.id) }
            XCTAssertEqual(after.toGet.map(\.text), ["Picnic rolls"] + before.toGet.map(\.text))
            XCTAssertEqual(after.toGet.first?.added?.person, other.id)
        }
    }

    private static func addFurnace(in store: HomeStore) async throws -> Done {
        try await store.change {
            try await $0.addEntity(NewEntity(name: "The furnace", fields: .appliance(ApplianceFields(kind: .set("furnace")))))
        }
    }
}
