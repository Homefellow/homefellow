import SwiftUI
import UIKit
import XCTest
@testable import Homefellow

/// Give MainTabs the space and size class of a full or split window.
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
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap {
            $0 as? UIWindowScene
        }.first { $0.activationState == .foregroundActive })
        let store = HomeStore(runner: PreviewRunner(), preview: true)
        await store.refresh()
        try await store.changeApp(.lists, enabled: true)
        XCTAssertTrue(store.listsEnabled)
        let router = Router()
        let list = ListsLook.groceries
        router.choose(.list(list))
        let draft = store.listDraft(list)
        let text = "Rivera picnic pears"
        draft.text = text

        let window = UIWindow(windowScene: scene)
        let previousInk = StatusBarInk.shared.tabs
        let root = UIViewController()
        window.rootViewController = root
        let shell = UIHostingController(rootView: MainTabs()
            .environment(store)
            .environment(router)
            .environment(\.photoLoader, store.photoLoader)
            .environment(\.photosVersion, store.photosVersion))
        root.addChild(shell)
        root.view.addSubview(shell.view)
        shell.didMove(toParent: root)
        defer {
            window.isHidden = true
            window.rootViewController = nil
            StatusBarInk.shared.tabs = previousInk
        }

        func resize(width: CGFloat, compact: Bool) {
            shell.traitOverrides.horizontalSizeClass = compact ? .compact : .regular
            shell.view.frame = CGRect(x: 0, y: 0, width: width, height: 800)
            shell.view.layoutIfNeeded()
        }

        // Check the editor on screen as well as the stored draft. A vertical
        // SwiftUI text field can be backed by either UIKit text control.
        func visibleDraft(_ view: UIView) -> Bool {
            guard !view.isHidden, view.alpha > 0, view.window === window else { return false }
            if (view as? UITextView)?.text == text || (view as? UITextField)?.text == text {
                let box = view.convert(view.bounds, to: shell.view)
                return shell.view.bounds.intersects(box) && box.width > 10
            }
            return view.subviews.contains { visibleDraft($0) }
        }

        func check(_ width: CGFloat, compact: Bool, line: UInt = #line) async throws {
            resize(width: width, compact: compact)
            let detail = Pushed.list(ListRoute(id: list))
            for _ in 0..<80 {
                try await Task.sleep(for: .milliseconds(100))
                let selected = compact
                    ? router.place == .apps && router.morePaths[.apps] == [.lists, detail]
                    : router.place == .lists && router.sidebarList == list
                if selected && visibleDraft(shell.view) { break }
            }
            XCTAssertEqual(shell.view.bounds.width, width, accuracy: 0.5, line: line)
            XCTAssertEqual(draft.text, text, line: line)
            XCTAssertTrue(store.listDraft(list) === draft, line: line)
            XCTAssertEqual(router.place, compact ? .apps : .lists, line: line)
            if compact {
                XCTAssertNil(router.sidebarList, line: line)
                XCTAssertEqual(router.morePaths[.apps], [.lists, detail], line: line)
            } else {
                XCTAssertEqual(router.sidebarList, list, line: line)
            }
            XCTAssertTrue(visibleDraft(shell.view), "Draft field missing at \(width)", line: line)
        }
        // Drive the same selections as the phone bar and tablet dock. Wait for
        // the old editor to leave the screen before testing its restoration.
        func visitHousehold(compact: Bool) async throws {
            func select(_ place: Place) {
                if compact { router.tapTab(place) }
                else { router.choose(.place(place)) }
            }
            select(.home)
            for _ in 0..<80 {
                try await Task.sleep(for: .milliseconds(100))
                if !visibleDraft(shell.view) { break }
            }
            XCTAssertEqual(router.place, .home)
            XCTAssertFalse(visibleDraft(shell.view), "Groceries is still visible on Household")
            select(.apps)
        }

        resize(width: 820, compact: false)
        window.isHidden = false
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
