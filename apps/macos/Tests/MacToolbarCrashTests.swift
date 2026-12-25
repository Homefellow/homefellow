import AppKit
import SwiftUI
import XCTest
@testable import Homefellow

/// The crash in the window's toolbar (NSToolbar "already contains an item with the identifier
/// com.apple.SwiftUI.search"), from changing places after an event opened in a popover about 900 pt wide, and with the
/// inspector opening and closing at Large: the shell in a real window with its toolbar, driven through that sequence.
/// Before the fix it crashed on the first change of place; now no step leaves SwiftUI's search item in the toolbar,
/// or two search fields, or two of anything.
@MainActor
final class MacToolbarCrashTests: XCTestCase {
    private var window: NSWindow?

    override func tearDown() async throws {
        window?.close()
        window = nil
    }

    func testChangingPlacesAroundPopoversAndTheInspectorKeepsTheToolbarWhole() async throws {
        let store = HomeStore(runner: MacPreviewSeed(PreviewRunner()), preview: true)
        await store.refresh()
        let router = MacRouter()
        let host = NSHostingView(rootView: MacShellView(store: store, router: router).tint(MacPalette.controlOn))
        host.sceneBridgingOptions = [.toolbars, .title]
        let window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 900, height: 700),
                              styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
                              backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = host
        window.makeKeyAndOrderFront(nil)
        self.window = window
        await settle(1200)
        XCTAssertNotNil(window.toolbar, "the shell's toolbar is the window's")

        let places = MacSection.visibleSections(store.deviceApps.active)
        let event = TodayModel.shared.agendaRows.lazy.compactMap { row -> AgendaItem? in
            if case .event(let item, _, _) = row.kind, !item.isBusyOnly { return item } else { return nil }
        }.first
        let todo = store.todayTodos.first
        XCTAssertTrue(event != nil || todo != nil, "the preview home has something to open")

        for round in 0..<10 {
            // About 900 pt wide, now and then at Large, where it opens in the inspector instead.
            let large = round % 4 == 3
            window.setContentSize(CGSize(width: large ? 1280 : 900, height: 700))
            router.section = .today
            await settle(250)
            router.lastClick = round.isMultiple(of: 2) ? nil : MacClick(point: CGPoint(x: 300, y: 320), inContent: true, at: Date())
            if let event, round % 3 != 2 {
                router.openEvent(event.event, occurrence: event.occurrence)
            } else if let todo {
                router.inspectedStandIn = MacTodaySnapshots.standIn(todo, store: store)
                router.openTodo(todo.id)
            }
            await settle(500)
            if large { XCTAssertNotNil(router.inspected) } else { XCTAssertNotNil(router.popped) }
            assertWhole(window, "round \(round), open on Today")

            // Quickly from place to place, the popover still up as the first change comes.
            for step in 0..<3 {
                router.section = places[(round * 3 + step + 1) % places.count]
                await settle(step == 2 ? 400 : 40)
            }
            assertWhole(window, "round \(round), on \(router.section.rawValue)")
            if large {
                router.section = .calendar
                router.inspect(todo.map { .todo($0.id) }, animated: false)
                await settle(300)
                router.inspect(nil, animated: false)
                await settle(300)
                assertWhole(window, "round \(round), the inspector opened and closed")
            }
        }
    }

    func testHouseholdCommandBackRestoresSearchAndKeyboardFocus() async throws {
        let store = HomeStore(runner: MacPreviewSeed(PreviewRunner()), preview: true)
        await store.refresh()
        let result = try XCTUnwrap(store.lists.animals.first)
        let related = try XCTUnwrap(store.lists.people.first)
        let router = MacRouter()
        router.section = .home
        let host = NSHostingView(rootView: MacShellView(store: store, router: router).tint(MacPalette.controlOn))
        host.sceneBridgingOptions = [.toolbars, .title]
        let window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 1100, height: 720),
                              styleMask: [.titled, .closable, .resizable, .fullSizeContentView],
                              backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = host
        window.makeKeyAndOrderFront(nil)
        self.window = window
        await settle(650)
        func command(_ character: String, code: UInt16) throws {
            let key = try XCTUnwrap(NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: .command,
                timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                context: nil, characters: character, charactersIgnoringModifiers: character, isARepeat: false, keyCode: code))
            XCTAssertTrue(window.performKeyEquivalent(with: key))
        }
        try command("f", code: 3)
        await settle(350)
        let search = try XCTUnwrap(window.toolbar?.items.compactMap(\.view).flatMap { Self.searchFields(in: $0) }.first)
        let editor = try XCTUnwrap(search.currentEditor())
        XCTAssertTrue(editor === window.firstResponder)
        editor.insertText(result.name)
        await settle(400)
        XCTAssertEqual(router.homeSearchText, result.name)
        router.openHomeResult(result.id)
        await settle(350)
        router.openRelatedEntity(related.id)
        await settle(350)
        window.setContentSize(NSSize(width: 890, height: 640))
        await settle(300)
        XCTAssertEqual(router.selectedEntityID, related.id)
        try command("[", code: 33)
        await settle(350)
        XCTAssertEqual(router.selectedEntityID, result.id)
        window.setContentSize(NSSize(width: 1100, height: 720))
        await settle(300)
        try command("[", code: 33)
        await settle(550)
        XCTAssertNil(router.selectedEntityID)
        XCTAssertEqual(router.returnedHomeResult, result.id)
        let fields = window.toolbar?.items.compactMap(\.view).flatMap { Self.searchFields(in: $0) } ?? []
        let field = try XCTUnwrap(fields.first)
        XCTAssertEqual(field.stringValue, result.name)
        XCTAssertNotNil(field.currentEditor())
        XCTAssertTrue(field.currentEditor() === window.firstResponder)
    }

    // MARK: The toolbar's search and the popover's parts

    func testTheSearchFoldsWhereTheToolbarIsFull() {
        XCTAssertEqual(MacSearchWidth.of(.large), .field(300))
        XCTAssertEqual(MacSearchWidth.of(.medium), .field(300))
        XCTAssertEqual(MacSearchWidth.of(.medium, crowded: true), .field(220))
        XCTAssertEqual(MacSearchWidth.of(.large, inspecting: true), .folded)
    }

    func testThePopoverOpensClosesAndSaysWhenItClosed() async throws {
        let window = NSWindow(contentRect: NSRect(x: 80, y: 80, width: 600, height: 400), styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        self.window = window
        let anchor = NSView(frame: NSRect(x: 100, y: 100, width: 6, height: 6))
        window.contentView?.addSubview(anchor)
        window.makeKeyAndOrderFront(nil)

        let coordinator = MacPopover<Text>.Coordinator()
        var closedIDs: [UUID] = []
        coordinator.anchor = anchor
        coordinator.closed = { closedIDs.append($0) }
        let first = MacPopped(item: .todo("t1"), at: nil)
        coordinator.wanted = (first, AnyView(Text("one")))
        coordinator.settle()
        XCTAssertEqual(coordinator.shown?.id, first.id)
        XCTAssertTrue(coordinator.popover?.isShown == true)
        let popover = coordinator.popover

        // The same id with another item: the same popover shows it.
        let moved = MacPopped(id: first.id, item: .todo("t2"), at: nil)
        coordinator.wanted = (moved, AnyView(Text("two")))
        coordinator.settle()
        XCTAssertTrue(coordinator.popover === popover)
        XCTAssertEqual(coordinator.shown?.item, .todo("t2"))

        // Closed from outside (a click elsewhere, Escape): it says which it was. (Once it has finished opening: AppKit
        // doesn't close a popover that is still animating in.)
        await settle(600)
        popover?.performClose(nil)
        await settle(600)
        XCTAssertEqual(closedIDs, [first.id])
        XCTAssertNil(coordinator.popover)

        // Asked to close: it closes without saying so.
        coordinator.wanted = (MacPopped(item: .todo("t3"), at: CGPoint(x: 10, y: 10)), AnyView(Text("three")))
        coordinator.settle()
        XCTAssertTrue(coordinator.popover?.isShown == true)
        coordinator.wanted = nil
        coordinator.settle()
        await settle(400)
        XCTAssertNil(coordinator.popover)
        XCTAssertEqual(closedIDs, [first.id])
    }

    // MARK: Helpers

    /// No SwiftUI search item (the one NSToolbar allows only once), at most one search field, and no item twice (the
    /// system's spaces aside).
    private func assertWhole(_ window: NSWindow, _ when: String, file: StaticString = #filePath, line: UInt = #line) {
        let items = window.toolbar?.items ?? []
        let ids = items.map(\.itemIdentifier.rawValue)
        XCTAssertFalse(ids.contains("com.apple.SwiftUI.search"), "\(when): \(ids)", file: file, line: line)
        let own = ids.filter { !$0.hasPrefix("NSToolbar") }
        XCTAssertEqual(Set(own).count, own.count, "\(when): an item twice: \(ids)", file: file, line: line)
        let fields = items.compactMap(\.view).flatMap { Self.searchFields(in: $0) }
        XCTAssertLessThanOrEqual(fields.count, 1, "\(when): \(fields.count) search fields", file: file, line: line)
    }

    private static func searchFields(in view: NSView) -> [NSSearchField] {
        if let field = view as? NSSearchField { return [field] }
        return view.subviews.flatMap { searchFields(in: $0) }
    }

    /// Lets the main run loop go on (SwiftUI's updates, the toolbar's, the popover's) for a while.
    private func settle(_ milliseconds: Int) async {
        try? await Task.sleep(for: .milliseconds(milliseconds))
    }
}
