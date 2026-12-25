import AppKit
import SwiftUI
import XCTest
@testable import Homefellow

@MainActor
final class MacVisitWindowTests: XCTestCase {
    func testReturnSavesOnlyTheFocusedWindow() async throws {
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        let home = try await store.read { try await $0.homeLists() }
        let car = try XCTUnwrap(home.vehicles.first?.id)
        let today = store.today
        let page = try await store.read { try await $0.entityPage(car, today: today) }
        let history = try XCTUnwrap(page.service)
        let left = (VisitEditor(), MacRouter())
        let right = (VisitEditor(), MacRouter())
        func open(_ pair: (VisitEditor, MacRouter)) -> NSWindow {
            let sheet = MacServiceSheet(page: page, history: history, store: store,
                                        router: pair.1, edit: ServiceEdit(repeatWork: "oil_change"), editor: pair.0)
            let window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 550, height: 680),
                                  styleMask: [.titled, .closable], backing: .buffered, defer: false)
            window.isReleasedWhenClosed = false
            window.contentView = NSHostingView(rootView: sheet)
            window.orderFront(nil)
            return window
        }
        let first = open(left)
        let second = open(right)
        defer { first.close(); second.close() }
        for _ in 0..<100 where !left.0.loaded || !right.0.loaded {
            try await Task.sleep(for: .milliseconds(25))
        }
        XCTAssertTrue(left.0.loaded && right.0.loaded)
        left.0.form.note = "First"
        right.0.form.note = "Second"
        first.makeKeyAndOrderFront(nil)
        first.makeFirstResponder(nil)
        // Update the enabled default action. Send one Return directly
        // to this test window, never to the system's active application.
        await Task.yield()
        first.contentView?.layoutSubtreeIfNeeded()
        first.displayIfNeeded()
        let key = try XCTUnwrap(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: first.windowNumber,
            context: nil, characters: "\r", charactersIgnoringModifiers: "\r", isARepeat: false, keyCode: 36))
        first.sendEvent(key)
        for _ in 0..<80 where left.1.toast == nil {
            try await Task.sleep(for: .milliseconds(25))
        }
        XCTAssertEqual(left.1.toast?.message, "Maintenance saved")
        XCTAssertNotNil(left.1.toast?.undoEntry)
        XCTAssertFalse(left.0.canSave(today: today))
        XCTAssertNil(right.1.toast)
        XCTAssertEqual(right.0.form.note, "Second")
        XCTAssertTrue(right.0.canSave(today: today))
    }
}
