import SwiftUI
import UIKit
import XCTest
@testable import Homefellow

@MainActor
final class TodayMountedTests: XCTestCase {
    /// A keyboard can shrink the scroll viewport below the grid's stacking threshold.
    /// Replacing the editing column at that point dismisses the keyboard mid-entry.
    func testEditingKeepsTheGroceryColumnUntilTheWindowChangesWidth() async throws {
        let grid = MeasuredToday()
        try await MountedScreen.withContent(width: 960, height: 580, compact: false, content: {
            grid
        }) { screen in
            let original = try await grid.columns(in: screen)
            let height = original.bounds.height
            screen.resize(width: 960, height: 250, compact: false)
            let editing = try await grid.columns(in: screen)
            XCTAssertTrue(editing === original, "The keyboard should not replace the editing surface")
            XCTAssertEqual(editing.bounds.height, height, accuracy: 1)

            // A new width must discard the pre-keyboard height, even while editing.
            screen.resize(width: 760, height: 250, compact: false)
            try await grid.stack(in: screen)
            screen.resize(width: 960, height: 580, compact: false)
            _ = try await grid.columns(in: screen)
        }
    }

    func testAccessibilityTextStacksTheMountedBoardAndRestoresBothColumns() async throws {
        let grid = MeasuredToday()
        try await MountedScreen.withContent(width: 960, height: 580, compact: false, content: {
            grid
        }) { screen in
            _ = try await grid.columns(in: screen)
            screen.window.traitOverrides.preferredContentSizeCategory = .accessibilityExtraLarge
            try await grid.stack(in: screen)
            screen.window.traitOverrides.preferredContentSizeCategory = .large
            _ = try await grid.columns(in: screen)
        }
    }

    /// Exercise the real Today tile and its revision-driven reads, including the
    /// handoff between the editor and the preview household after pressing Return.
    func testHidingAndRestoringTheGroceryCardKeepsTheDraftAndSubmitsItOnce() async throws {
        let visible = TodayBoard(preset: nil, widgets: [
            WidgetPlacement(id: "groceries", on: true, variant: "list", size: .medium)
        ])
        let hidden = TodayBoard(preset: nil, widgets: [
            WidgetPlacement(id: "groceries", on: false, variant: "list", size: .medium),
            WidgetPlacement(id: "todos", on: true, variant: "list", size: .medium),
        ])
        let item = "Rivera picnic apples"
        let previous = TodayLook.store
        defer {
            TodayLook.store = previous
            TodayModel.accessChanged()
        }
        try await MountedScreen.withTabs(width: 375, compact: true, prepare: { store, _ in
            try await store.changeApp(.lists, enabled: true)
            try await store.change { try await $0.setTodayBoard(board: visible) }
            store.listDraft(ListsLook.groceries).text = item
        }) { screen in
            let store = screen.store
            let before = try await store.read { try await $0.familyList(nil) }
            let draft = store.listDraft(before.id)
            try await screen.wait(for: "Missing Today grocery entry") {
                screen.editor(text: item, requireHit: true) != nil
            }
            try await store.change { try await $0.setTodayBoard(board: hidden) }
            try await screen.wait(for: "The hidden card left its editor on Today") {
                screen.editor(text: item) == nil
            }
            XCTAssertEqual(draft.text, item)
            try await store.change { try await $0.setTodayBoard(board: visible) }
            try await screen.wait(for: "Restored card lost its editable draft") {
                screen.editor(text: item, requireHit: true) != nil
            }
            let revision = store.revision
            draft.text += "\n"
            try await screen.wait(for: "Return did not save the draft") {
                store.revision > revision && draft.text.isEmpty
            }
            let after = try await store.read { try await $0.familyList(nil) }
            XCTAssertEqual(after.toGet.count, before.toGet.count + 1)
            XCTAssertEqual(after.toGet.filter { $0.text == item }.count, 1)
            XCTAssertTrue(draft.unsent.isEmpty)
        }
    }
}

/// Measure the native views attached to the real grid. During a column change
/// the outgoing and incoming arrangements can briefly coexist.
private struct MeasuredToday: View {
    private let samples = Samples()

    @MainActor private final class Samples {
        var views = [Tile]()
    }

    private final class Tile: UIView {
        var card = ""
        var viewport = CGSize.zero
        var fitted = false
    }

    private struct Marker: UIViewRepresentable {
        let samples: Samples
        let card: String
        let viewport: CGSize
        let fitted: Bool

        func makeUIView(context: Context) -> Tile {
            let tile = Tile()
            samples.views.append(tile)
            return tile
        }

        func updateUIView(_ view: Tile, context: Context) {
            view.card = card
            view.viewport = viewport
            view.fitted = fitted
        }
    }

    var body: some View {
        GeometryReader { viewport in
            TodayGrid(cards: [
                WidgetPlacement(id: "schedule", on: true, variant: "timeline", size: .leftHalf),
                WidgetPlacement(id: "groceries", on: true, variant: "list", size: .medium)
            ], wall: false, enteringGroceries: true, groceryCount: 2, banner: { EmptyView() }) { item, fitted in
                Color.clear
                    .frame(minHeight: 60, maxHeight: fitted ? .infinity : 60)
                    .background(Marker(samples: samples, card: item.id, viewport: viewport.size, fitted: fitted))
            }
        }
        .ignoresSafeArea()
    }

    private func tiles(in screen: MountedScreen, fitted: Bool) async throws -> (Tile, Tile) {
        var live = [Tile]()
        try await screen.wait(for: "Expected two cards at \(screen.view.bounds.size), fitted \(fitted)") {
            live = samples.views.filter { $0.window === screen.window && !$0.bounds.isEmpty }
            return live.count == 2 && live.allSatisfy { $0.viewport == screen.view.bounds.size && $0.fitted == fitted }
        }
        return (try XCTUnwrap(live.first { $0.card == "schedule" }), try XCTUnwrap(live.first { $0.card == "groceries" }))
    }

    func columns(in screen: MountedScreen) async throws -> UIView {
        let (schedule, groceries) = try await tiles(in: screen, fitted: true)
        let left = schedule.convert(schedule.bounds, to: screen.view)
        let right = groceries.convert(groceries.bounds, to: screen.view)
        XCTAssertLessThan(left.maxX, right.minX)
        XCTAssertEqual(left.minY, right.minY, accuracy: 1)
        XCTAssertEqual(right.maxX, screen.view.bounds.maxX, accuracy: 1)
        return groceries
    }

    func stack(in screen: MountedScreen) async throws {
        let (schedule, groceries) = try await tiles(in: screen, fitted: false)
        let top = schedule.convert(schedule.bounds, to: screen.view)
        let bottom = groceries.convert(groceries.bounds, to: screen.view)
        XCTAssertLessThan(top.maxY, bottom.minY)
        XCTAssertEqual(top.width, screen.view.bounds.width, accuracy: 1)
        XCTAssertEqual(bottom.width, top.width, accuracy: 1)
    }
}
