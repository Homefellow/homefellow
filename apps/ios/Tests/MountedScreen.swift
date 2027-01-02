import SwiftUI
import UIKit
import XCTest
@testable import Homefellow

/// A real SwiftUI shell in the test app. Each journey owns its window and household.
@MainActor
struct MountedScreen {
    let store: HomeStore
    let router: Router
    let window: UIWindow
    private let host: UIViewController
    var view: UIView { host.view }

    private final class Root: UIViewController {
        var appeared = false

        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            appeared = true
        }
    }

    static func withTabs(
        width: CGFloat, height: CGFloat = 800, compact: Bool,
        runner: CoreRunner = PreviewRunner(),
        prepare: @MainActor (HomeStore, Router) async throws -> Void = { _, _ in },
        _ check: @MainActor (MountedScreen) async throws -> Void
    ) async throws {
        try await withContent(width: width, height: height, compact: compact, runner: runner,
                              prepare: prepare, content: { MainTabs() }, check)
    }

    #if DEBUG
    /// Launch through the same places as the installed previews. Different
    /// households can reuse the same row IDs within this test process.
    static func withPreview(
        _ place: String, compact: Bool, height: CGFloat? = nil,
        _ check: @MainActor (MountedScreen) async throws -> Void
    ) async throws {
        let variant = HomePreview.variant
        let search = HomeDebug.search, name = HomeDebug.openName, sheet = HomeDebug.pageSheet
        let setup = AddDebug.setup, query = AddDebug.query
        let opened = PageWarming.personOpened
        var ids = Set<RowID>()
        var previous: [EntityPage] = []
        defer {
            HomePreview.variant = variant
            HomeDebug.search = search
            HomeDebug.openName = name
            HomeDebug.pageSheet = sheet
            AddDebug.setup = setup
            AddDebug.query = query
            PageWarming.personOpened = opened
            PageReadAhead.remove(ids)
            for page in previous { PageReadAhead.keep(page) }
        }
        HomePreview.variant = nil
        AddDebug.query = nil
        AddDebug.setup = nil
        HomeDebug.search = nil
        HomeDebug.openName = nil
        HomeDebug.pageSheet = nil
        let runner = PreviewRunner(input: PreviewInput(place: place, allApps: false))
        try await withTabs(width: compact ? 390 : 820, height: height ?? (compact ? 800 : 1150),
                           compact: compact, runner: runner, prepare: { store, router in
            ids = Set(store.everyone.map(\.id))
            previous = ids.compactMap { PageReadAhead.page($0) }
            PageReadAhead.remove(ids)
            router.go(to: place)
        }, check)
    }
    #endif

    /// Mount just the production view under test when navigation is not part of the scenario.
    static func withContent<Content: View>(
        width: CGFloat, height: CGFloat = 800, compact: Bool,
        runner: CoreRunner = PreviewRunner(),
        prepare: @MainActor (HomeStore, Router) async throws -> Void = { _, _ in },
        @ViewBuilder content: @MainActor () -> Content,
        _ check: @MainActor (MountedScreen) async throws -> Void
    ) async throws {
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap {
            $0 as? UIWindowScene
        }.first { $0.activationState == .foregroundActive })
        // Keep background sync and device preferences off even with a real Rust
        // runner. The test controls delivery to its disposable second device.
        let store = HomeStore(runner: runner, preview: true)
        await store.refresh()
        let router = Router()
        try await prepare(store, router)

        // These assertions observe settled content. Keep motion and gesture
        // tests on the ordinary animation clock outside this window's lifetime.
        let animations = UIView.areAnimationsEnabled
        UIView.setAnimationsEnabled(false)
        defer { UIView.setAnimationsEnabled(animations) }
        let previousInk = StatusBarInk.shared.tabs
        let window = UIWindow(windowScene: scene)
        defer {
            window.endEditing(true)
            window.isHidden = true
            window.rootViewController = nil
            StatusBarInk.shared.tabs = previousInk
        }
        // A child controller can represent a split window independently of the simulator size.
        let root = Root()
        window.rootViewController = root
        let host = UIHostingController(rootView: content()
            .environment(store)
            .environment(router)
            .environment(\.accessibilityEnabled, true)
            .environment(\.photoLoader, store.photoLoader)
            .environment(\.photosVersion, store.photosVersion))
        root.addChild(host)
        root.view.addSubview(host.view)
        host.didMove(toParent: root)
        let screen = MountedScreen(store: store, router: router, window: window, host: host)
        screen.resize(width: width, height: height, compact: compact)
        window.isHidden = false
        window.layoutIfNeeded()
        // A short check can otherwise tear down a window mid-appearance.
        try await screen.wait(for: "Test window did not appear") { root.appeared }
        try await check(screen)
    }

    func resize(width: CGFloat, height: CGFloat = 800, compact: Bool) {
        host.traitOverrides.horizontalSizeClass = compact ? .compact : .regular
        view.frame = CGRect(x: 0, y: 0, width: width, height: height)
        view.layoutIfNeeded()
    }

    func wait(for message: String, file: StaticString = #filePath, line: UInt = #line,
              _ ready: @MainActor () -> Bool) async throws {
        // A returning editor can already accept hits while its navigation bar
        // is still animating. Let UIKit finish before another action or teardown.
        @MainActor func transitioning(_ controller: UIViewController) -> Bool {
            if controller.transitionCoordinator != nil { return true }
            for child in controller.children where transitioning(child) { return true }
            return false
        }
        @MainActor func busy() -> Bool {
            var current = window.rootViewController
            while let controller = current {
                if transitioning(controller) { return true }
                current = controller.presentedViewController
            }
            return false
        }
        let deadline = ContinuousClock.now + .seconds(8)
        while ContinuousClock.now < deadline {
            if !busy() && ready() { return }
            try await Task.sleep(for: .milliseconds(8))
        }
        let moving = busy()
        _ = try XCTUnwrap(!moving && ready() ? true : nil, moving ? "Unfinished navigation. \(message)" : message,
                          file: file, line: line)
    }

    /// A control behind a modal sheet cannot satisfy a check on the sheet.
    private var foreground: UIView {
        var controller = window.rootViewController?.presentedViewController
        while let next = controller?.presentedViewController { controller = next }
        return controller?.view ?? view
    }

    /// SwiftUI exposes many buttons as accessibility elements without a corresponding
    /// UIView. Look them up again after every change, as SwiftUI may replace the node.
    func element(matching matches: (NSObject) -> Bool) -> NSObject? {
        var visited = Set<ObjectIdentifier>()
        @MainActor func find(_ item: NSObject) -> NSObject? {
            guard visited.insert(ObjectIdentifier(item)).inserted else { return nil }
            if let v = item as? UIView, v.isHidden || v.alpha <= 0 || v.window !== window { return nil }
            if item.isAccessibilityElement && matches(item) { return item }
            guard !item.accessibilityElementsHidden else { return nil }
            if let children = item.accessibilityElements {
                for case let child as NSObject in children {
                    if let result = find(child) { return result }
                }
            } else {
                let count = item.accessibilityElementCount()
                if count > 0 && count != NSNotFound {
                    for i in 0..<count {
                        if let child = item.accessibilityElement(at: i) as? NSObject,
                           let result = find(child) { return result }
                    }
                }
            }
            if let v = item as? UIView {
                for child in v.subviews {
                    if let result = find(child) { return result }
                }
            }
            return nil
        }
        return find(foreground)
    }

    /// The accessibility tree can include rows clipped by a scroll view.
    /// Verify the whole frame fits and a center touch lands in that viewport.
    func visibleRow(_ row: NSObject?) -> Bool {
        guard let row, !row.accessibilityTraits.contains(.notEnabled),
              let coordinates = window.windowScene?.screen.coordinateSpace else { return false }
        let frame = coordinates.convert(row.accessibilityFrame, to: window)
        let center = CGPoint(x: frame.midX, y: frame.midY)
        guard !frame.isEmpty, window.bounds.contains(frame),
              let hit = window.hitTest(center, with: nil) else { return false }
        return control(UIScrollView.self) { scroll in
            hit.isDescendant(of: scroll) && scroll.bounds.contains(scroll.convert(frame, from: window))
        } != nil
    }

    func button(_ label: String) -> NSObject? {
        element { $0.accessibilityTraits.contains(.button) && $0.accessibilityLabel == label }
    }

    func button(prefix: String) -> NSObject? {
        element { $0.accessibilityTraits.contains(.button) && $0.accessibilityLabel?.hasPrefix(prefix) == true }
    }

    func activate(_ label: String, file: StaticString = #filePath, line: UInt = #line) async throws {
        var target: NSObject?
        try await wait(for: "No enabled button for \(label)", file: file, line: line) {
            target = button(label)
            return target?.accessibilityTraits.contains(.notEnabled) == false
        }
        let action = try XCTUnwrap(target, file: file, line: line)
        // A navigation bar exposes the control that owns the action and a
        // second, decorative button. Dispatch once to the owning control.
        if let control = action as? UIControl, control.allControlEvents.contains(.primaryActionTriggered) {
            control.sendActions(for: .primaryActionTriggered)
        } else {
            XCTAssertTrue(action.accessibilityActivate(), "Could not activate \(label)", file: file, line: line)
        }
    }

    /// Pop the actual stack. The test observes SwiftUI's write back to the router.
    func back(file: StaticString = #filePath, line: UInt = #line) throws {
        let bar = try XCTUnwrap(control(UINavigationBar.self) { $0.backItem != nil }, file: file, line: line)
        let navigation = try XCTUnwrap(bar.delegate as? UINavigationController, file: file, line: line)
        _ = try XCTUnwrap(navigation.popViewController(animated: true), file: file, line: line)
    }

    /// Inspect public UIKit controls, independent of SwiftUI's private container hierarchy.
    /// Layout is relative to the host, which can be wider than the simulator window.
    func control<T: UIView>(_ type: T.Type, matching matches: (T) -> Bool = { _ in true }) -> T? {
        let surface = foreground
        @MainActor func find(in candidate: UIView) -> T? {
            guard !candidate.isHidden, candidate.alpha > 0, candidate.window === window else { return nil }
            if let control = candidate as? T, matches(control), !control.bounds.isEmpty,
               surface.bounds.intersects(control.convert(control.bounds, to: surface)) {
                return control
            }
            for child in candidate.subviews {
                if let result = find(in: child) { return result }
            }
            return nil
        }
        return find(in: surface)
    }

    /// Vertical SwiftUI fields can use either text control. For a tap target,
    /// also require a center hit inside the actual simulator window.
    func editor(text: String, requireHit: Bool = false) -> UIView? {
        control(UIView.self) { candidate in
            guard (candidate as? UITextView)?.text == text || (candidate as? UITextField)?.text == text,
                  candidate.bounds.width > 10 else { return false }
            if !requireHit { return true }
            let center = candidate.convert(CGPoint(x: candidate.bounds.midX, y: candidate.bounds.midY), to: window)
            return window.hitTest(center, with: nil)?.isDescendant(of: candidate) == true
        }
    }
}
