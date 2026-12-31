import UIKit
import XCTest
@testable import Homefellow

@MainActor
final class ListEntryMountedTests: XCTestCase {
    /// Changing the detail in the same navigation stack must switch both the
    /// displayed text and the destination of the next write.
    func testPastedLinesSaveOnceToTheSelectedListAndPreserveTheOtherDraft() async throws {
        let groceries = ListsLook.groceries
        let original = "Pears for the picnic"
        try await MountedScreen.withTabs(width: 375, compact: true, prepare: { store, router in
            try await store.changeApp(.lists, enabled: true)
            store.listDraft(groceries).text = original
            router.choose(.list(groceries))
        }) { screen in
            let store = screen.store
            let lists = try await store.read { try await $0.familyLists() }
            let other = try XCTUnwrap(lists.first { $0.name == "Costco" }?.id)
            let draft = store.listDraft(other)
            draft.text = "Jasmine rice"
            let untouched = try await store.read { try await $0.familyList(groceries) }
            let before = try await store.read { try await $0.familyList(other) }

            @MainActor func showing(_ text: String) async throws {
                try await screen.wait(for: "The active list lost its draft") {
                    screen.editor(text: text, requireHit: true) != nil
                }
            }
            try await showing(original)
            screen.router.openApp(.lists, detail: [.list(ListRoute(id: other))])
            try await showing(draft.text)
            let revision = store.revision
            // Exercise the mounted editor's change handler, including the
            // whitespace cleanup and delivery through the preview household.
            draft.text = "  Jasmine\nrice 🍚\n"
            try await screen.wait(for: "The editor did not commit the pasted item") {
                store.revision > revision && draft.text.isEmpty
            }
            let saved = try await store.read { try await $0.familyList(other) }
            XCTAssertEqual(saved.toGet.map(\.text), ["Jasmine rice 🍚"] + before.toGet.map(\.text))
            XCTAssertEqual(saved.toGet.first?.added?.person, store.me)
            XCTAssertTrue(draft.unsent.isEmpty)
            screen.router.openApp(.lists, detail: [.list(ListRoute(id: groceries))])
            try await showing(original)
            let groceriesAfter = try await store.read { try await $0.familyList(groceries) }
            XCTAssertEqual(groceriesAfter.toGet, untouched.toGet)
        }
    }

    func testDisablingListsWhileEditingClosesThePageAndBlocksStaleLinks() async throws {
        let list = ListsLook.groceries
        let detail = Pushed.list(ListRoute(id: list))
        let text = "Picnic bread"
        try await MountedScreen.withTabs(width: 820, compact: false, prepare: { store, router in
            try await store.changeApp(.lists, enabled: true)
            store.listDraft(list).text = text
            router.choose(.list(list))
        }) { screen in
            let router = screen.router
            try await screen.wait(for: "Missing the split-view editor") {
                screen.editor(text: text) != nil
            }
            try await screen.store.changeApp(.lists, enabled: false)
            try await screen.wait(for: "The disabled app left its editor open") {
                router.place == .apps && screen.editor(text: text) == nil
            }
            XCTAssertNil(router.sidebarList)
            screen.resize(width: 375, compact: true)
            router.openApp(.lists, detail: [detail])
            XCTAssertTrue(router.stack(.apps).wrappedValue.isEmpty)
            try await screen.store.changeApp(.lists, enabled: true)
            try await screen.wait(for: "The re-enabled app did not become available") {
                router.permits(.lists)
            }
            XCTAssertTrue(router.stack(.apps).wrappedValue.isEmpty)
            router.openApp(.lists, detail: [detail])
            try await screen.wait(for: "Reopening the list lost the unsent draft") {
                screen.editor(text: text, requireHit: true) != nil
            }
        }
    }
}
