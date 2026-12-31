import UIKit
import XCTest
@testable import Homefellow

/// Save from General Add. The installed Kitchen journey still covers the tile,
/// the phone keyboard and Back through an area on both devices.
@MainActor
final class HouseholdSaveMountedTests: XCTestCase {
    func testUndoFromNewPageReturnsToHouseholdWithoutTheRecord() async throws {
        try await withHousehold(compact: true) { screen in
            let fridge = try await self.generalAdd(screen)
            try await screen.activate("Undo")
            try await screen.wait(for: "Undo did not restore the empty Kitchen tile") {
                self.kitchen(screen)?.contains("Add a fridge") == true && screen.router.homePath.isEmpty
            }
            XCTAssertNil(screen.button("Edit"))
            XCTAssertNil(screen.store.entity(fridge.id))
            XCTAssertNil(PageReadAhead.page(fridge.id))
        }
    }

    func testGeneralAddOpensTheSavedPageAndBackReturnsToHousehold() async throws {
        try await withHousehold(compact: false) { screen in
            let fridge = try await self.generalAdd(screen)
            try screen.back()
            try await self.checkKitchen(screen, saved: fridge)
        }
    }

    private func withHousehold(compact: Bool, _ check: @MainActor (MountedScreen) async throws -> Void) async throws {
        let opened = PageWarming.personOpened
        defer {
            PageWarming.personOpened = opened
            HomeNav.shared.clearAdditions()
        }
        try await MountedScreen.withTabs(width: compact ? 390 : 820, compact: compact, prepare: { _, router in
            router.place = .home
        }) { screen in
            let existing = Set(screen.store.lists.appliances.map(\.id))
            defer {
                screen.router.note = nil
                PageReadAhead.remove(Set(screen.store.lists.appliances.map(\.id)).subtracting(existing))
            }
            try await screen.wait(for: "The Household board did not appear") { self.kitchen(screen) != nil }
            try await check(screen)
        }
    }

    private func generalAdd(_ screen: MountedScreen) async throws -> EntitySummary {
        screen.router.present(.catalog(.appliance(kind: "fridge", brand: nil), subject: nil))
        try await screen.activate("LG")
        // The toolbar can change before the brand chooser has disappeared.
        try await screen.wait(for: "The LG install step did not replace the chooser") {
            screen.button("LG, change") != nil && screen.button("LG") == nil &&
                screen.control(UINavigationBar.self) { $0.topItem?.title == "Fridge" } != nil
        }
        try await screen.activate("Save now")
        try await screen.wait(for: "The new fridge was not saved") {
            screen.router.sheet == nil && screen.store.householdContent(.kitchen).saved.contains { $0.name == "The fridge" }
        }
        let fridge = try XCTUnwrap(screen.store.householdContent(.kitchen).saved.first { $0.name == "The fridge" })
        try await screen.wait(for: "The editable page for the saved fridge never appeared") {
            PageReadAhead.page(fridge.id)?.name == fridge.name && screen.button("Edit") != nil
        }
        XCTAssertEqual(screen.router.homePath, [.page(fridge.id)])
        return fridge
    }

    private func kitchen(_ screen: MountedScreen) -> String? {
        guard screen.button("Add to Household") != nil,
              let kitchen = screen.store.householdAreas.first(where: { $0.id == .kitchen }) else { return nil }
        return kitchen.id.savedLabel(kitchen.saved) + " " + kitchen.id.summary(kitchen.saved)
    }

    private func checkKitchen(_ screen: MountedScreen, saved row: EntitySummary) async throws {
        try await screen.wait(for: "Back did not return to the updated Kitchen tile") {
            guard let summary = self.kitchen(screen) else { return false }
            return summary.contains("1 saved") && summary.contains("LG fridge")
        }
        XCTAssertTrue(screen.router.homePath.isEmpty)
        XCTAssertEqual(screen.store.householdContent(.kitchen).saved.map(\.id), [row.id])
    }
}
