import UIKit
import XCTest
@testable import Homefellow

@MainActor
final class RenderedVariantsTests: XCTestCase {
    /// ListScreen's quick entry must scale with Dynamic Type, but a long draft
    /// should scroll within one line instead of pushing the list down.
    func testLongGroceryDraftScalesWithoutGrowingExtraLines() async throws {
        let expanded = ProcessInfo.processInfo.environment["HF_RENDER_VARIANTS"] == "1"
        let widths: [CGFloat] = expanded ? [320, 340, 360, 375, 390] : [320]
        let items = expanded ? ["Tea", "豆乳", "قهوة", "🍐", "Cafe\u{301}"] : ["Tea"]
        let list = ListsLook.groceries
        try await MountedScreen.withTabs(width: 320, compact: true, prepare: { store, router in
            try await store.changeApp(.lists, enabled: true)
            router.choose(.list(list))
        }) { screen in
            let draft = screen.store.listDraft(list)
            var rendered = 0

            @MainActor func height(_ text: String, size: UIContentSizeCategory, variant: String) async throws -> CGFloat {
                draft.text = text
                try await screen.wait(for: "Draft missing or unreachable at \(variant)") {
                    screen.editor(text: text, requireHit: true)?.traitCollection.preferredContentSizeCategory == size
                }
                screen.view.layoutIfNeeded()
                let field = try XCTUnwrap(screen.editor(text: text, requireHit: true), variant)
                let frame = field.convert(field.bounds, to: screen.view)
                XCTAssertTrue(screen.view.bounds.contains(frame), "Clipped editor at \(variant)")
                XCTAssertGreaterThanOrEqual(frame.width, Space.tapTarget, variant)
                rendered += 1
                return frame.height
            }

            for width in widths {
                screen.resize(width: width, compact: true)
                var normalHeight: CGFloat = 0
                for size in [UIContentSizeCategory.large, .accessibilityExtraLarge] {
                    screen.window.traitOverrides.preferredContentSizeCategory = size
                    for (index, item) in items.enumerated() {
                        let variant = "\(width) pt, \(size.rawValue), sample \(index)"
                        let short = try await height(item, size: size, variant: variant)
                        let long = try await height(String(repeating: item + " ", count: 20), size: size, variant: variant)
                        XCTAssertEqual(long, short, accuracy: 1, "Extra lines at \(variant)")
                        if index == 0 {
                            if size == .large { normalHeight = short }
                            else { XCTAssertGreaterThan(short, normalHeight, "Text did not scale at \(variant)") }
                        }
                    }
                }
            }
            if expanded { print("Verified \(rendered) grocery editor variants") }
        }
    }
}
