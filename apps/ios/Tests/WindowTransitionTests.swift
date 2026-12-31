import UIKit
import XCTest
@testable import Homefellow

/// Let the rendered shell move the selection between the sidebar and phone stack.
@MainActor
final class WindowTransitionTests: XCTestCase {
    func testTheSameGroceryDraftStaysVisibleAcrossSplitWidths() async throws {
        try await checkGroceryDraft(switchTabs: false)
    }

    func testReturningToAppsRestoresTheGroceryDraft() async throws {
        try await checkGroceryDraft(switchTabs: true)
    }

    private func checkGroceryDraft(switchTabs: Bool) async throws {
        let list = ListsLook.groceries
        let text = "Rivera picnic pears"
        var original: ListEntryDraft?
        try await MountedScreen.withTabs(width: 820, compact: false, prepare: { store, router in
            try await store.changeApp(.lists, enabled: true)
            XCTAssertTrue(store.listsEnabled)
            router.choose(.list(list))
            let draft = store.listDraft(list)
            draft.text = text
            original = draft
        }) { screen in
            let router = screen.router
            let draft = try XCTUnwrap(original)
            let detail = Pushed.list(ListRoute(id: list))

            @MainActor func check(_ width: CGFloat, compact: Bool, line: UInt = #line) async throws {
                screen.resize(width: width, compact: compact)
                // On a phone the simulated sidebar may extend beyond the window.
                let requireHit = compact || width <= screen.window.bounds.width
                try await screen.wait(for: "Draft field unavailable at \(width)", line: line) {
                    let selected = compact
                        ? router.place == .apps && router.morePaths[.apps] == [.lists, detail]
                        : router.place == .lists && router.sidebarList == list
                    return selected && screen.editor(text: text, requireHit: requireHit) != nil
                }
                XCTAssertEqual(screen.view.bounds.width, width, accuracy: 0.5, line: line)
                XCTAssertEqual(draft.text, text, line: line)
                XCTAssertTrue(screen.store.listDraft(list) === draft, line: line)
                XCTAssertEqual(router.place, compact ? .apps : .lists, line: line)
                if compact {
                    XCTAssertNil(router.sidebarList, line: line)
                    XCTAssertEqual(router.morePaths[.apps], [.lists, detail], line: line)
                } else {
                    XCTAssertEqual(router.sidebarList, list, line: line)
                }
            }

            // Wait for the old editor to leave the screen before testing its restoration.
            @MainActor func visitHousehold(compact: Bool) async throws {
                @MainActor func select(_ place: Place) {
                    if compact { router.tapTab(place) }
                    else { router.choose(.place(place)) }
                }
                select(.home)
                try await screen.wait(for: "Household did not replace the grocery editor") {
                    guard screen.editor(text: text) == nil else { return false }
                    // During a tab change the editor disappears before the board accepts touches.
                    guard compact else { return true }
                    let center = CGPoint(x: screen.view.bounds.midX, y: screen.view.bounds.midY)
                    guard let hit = screen.window.hitTest(screen.view.convert(center, to: screen.window), with: nil)
                        else { return false }
                    return screen.control(UIScrollView.self) { hit.isDescendant(of: $0) } != nil
                }
                XCTAssertEqual(router.place, .home)
                select(.apps)
            }

            try await check(820, compact: false)
            if switchTabs {
                try await visitHousehold(compact: false)
                try await check(820, compact: false)
            }
            try await check(390, compact: true)
            if switchTabs {
                try await visitHousehold(compact: true)
                try await check(390, compact: true)
            } else {
                try await check(650, compact: false)
                try await check(820, compact: false)
            }
        }
    }
}
