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

    func testRoomAloneCanBeSavedAndAnUntouchedDraftClosesImmediately() async throws {
        try await withHousehold(compact: false) { screen in
            let restore = self.resetKitchenSuggestions(in: screen)
            defer { restore() }
            try await screen.wait(for: "Missing Kitchen tile") {
                guard let tile = screen.button(prefix: "Kitchen") else { return false }
                return UIDevice.current.userInterfaceIdiom != .pad || screen.visibleRow(tile)
            }
            let kitchen = try XCTUnwrap(screen.button(prefix: "Kitchen"))
            XCTAssertTrue(kitchen.accessibilityActivate())
            try await screen.activate("Fridge")
            try await screen.wait(for: "Fridge did not open the brand chooser") { screen.button("LG") != nil }
            try await screen.activate("Close")
            try await screen.wait(for: "Untouched draft did not return directly to the Kitchen") {
                screen.router.sheet == nil && screen.button("Fridge") != nil
            }
            try await screen.activate("Fridge")
            try await screen.activate("Room")
            try await screen.activate("Garage")
            @MainActor func garageSelected() -> Bool {
                screen.button("Garage")?.accessibilityTraits.contains(.selected) == true
            }
            try await screen.wait(for: "Garage was not selected", garageSelected)
            XCTAssertNil(screen.button("Save now"))
            if UIDevice.current.userInterfaceIdiom == .pad {
                try await screen.wait(for: "The room-only review obscured the water filter shortcut") {
                    screen.visibleRow(screen.button("Water filter"))
                }
            }
            try await screen.activate("Water filter")
            try await screen.wait(for: "Water filter question missing") { screen.button("Yes") != nil }
            try await screen.activate("Next")
            try await screen.wait(for: "Water filter step lost the room", garageSelected)
            try await screen.activate("Add the fridge")
            try await screen.wait(for: "Room-only save did not return to the saved fridge in the Kitchen") {
                screen.router.sheet == nil && screen.router.homePath == [.householdArea(.kitchen)] &&
                    screen.button(prefix: "The fridge") != nil
            }
            let fridge = try XCTUnwrap(screen.store.householdContent(.kitchen).saved.first { $0.name == "The fridge" })
            XCTAssertEqual(fridge.location, "garage")
            XCTAssertNil(fridge.make)
        }
    }

    // Both the area switch and individual suggestions persist across preview launches.
    private func resetKitchenSuggestions(in screen: MountedScreen) -> () -> Void {
        let defaults = UserDefaults.standard
        let key = HouseholdArea.kitchen.reviewKey(screen.store.status)
        let keys = [key, key + ".choices"]
        let previous = keys.map { defaults.object(forKey: $0) }
        for key in keys { defaults.removeObject(forKey: key) }
        return {
            for (key, value) in zip(keys, previous) { defaults.set(value, forKey: key) }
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
            let existing = Set(screen.store.everyone.map(\.id))
            let previous = existing.compactMap { PageReadAhead.page($0) }
            PageReadAhead.remove(existing)
            defer {
                screen.router.note = nil
                PageReadAhead.remove(existing.union(screen.store.everyone.map(\.id)))
                for page in previous { PageReadAhead.keep(page) }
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
