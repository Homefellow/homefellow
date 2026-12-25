import XCTest
import SwiftUI
import UIKit
@testable import Homefellow

// Polish round eight: the words on a painting's sky gone before the clock, and a
// guard on the status bar's ink, which rests on the app's own root controller (App/StatusBarInk.swift).

@MainActor
final class RoundEightTests: XCTestCase {

    // MARK: The sky's words and the clock (Design/Paintings.swift, iphone-r7n001)

    func testTheSkysWordsAreGoneBeforeTheyReachTheClock() {
        // The status bar ends at the dynamic island's 62 pt: the toolbar's row under it reaches the painting's clearance.
        XCTAssertEqual(SkyWordsClear.statusBarFoot, PaintingHeader<EmptyView>.clearance - SkyWordsClear.toolbarRow)
        XCTAssertEqual(SkyWordsClear.statusBarFoot, 62)
        // At rest (just under the toolbar's row), pulled down, and until within the ramp of the status bar: all there.
        XCTAssertEqual(SkyWordsClear.opacity(top: PaintingHeader<EmptyView>.clearance + Space.xs), 1)
        XCTAssertEqual(SkyWordsClear.opacity(top: 400), 1)
        XCTAssertEqual(SkyWordsClear.opacity(top: SkyWordsClear.statusBarFoot + SkyWordsClear.ramp), 1)
        // Half way through the ramp, half there; from the status bar's foot up (under the clock), none.
        XCTAssertEqual(SkyWordsClear.opacity(top: SkyWordsClear.statusBarFoot + SkyWordsClear.ramp / 2), 0.5, accuracy: 0.001)
        XCTAssertEqual(SkyWordsClear.opacity(top: SkyWordsClear.statusBarFoot), 0)
        XCTAssertEqual(SkyWordsClear.opacity(top: 20), 0)
        XCTAssertEqual(SkyWordsClear.opacity(top: -150), 0)
    }

    // MARK: The status bar's ink still takes (App/StatusBarInk.swift)

    /// The app's own window's root controller: the app's `AppRootController`, made by its scene delegate, which asks
    /// `StatusBarInk` first. Fails if the window's root stops being the app's own controller, or it stops answering for
    /// the status bar.
    func testTheWindowsRootControllerFollowsTheAppsInk() throws {
        // The app's window, once it is up and visible.
        func appRoot() -> UIViewController? {
            UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap(\.windows)
                .first { $0.windowLevel == .normal && !$0.isHidden && $0.rootViewController != nil }?.rootViewController
        }
        let deadline = Date.now.addingTimeInterval(20)
        while Date.now < deadline, !(appRoot() is AppRootController) {
            RunLoop.main.run(until: .now + 0.1)
        }
        let found = try XCTUnwrap(appRoot(), "no app window")
        let host = try XCTUnwrap(found as? AppRootController, "the window's root (\(type(of: found))) is not the app's own controller")

        let ink = StatusBarInk.shared
        let kept = (ink.launch, ink.tabs)
        defer {
            ink.launch = kept.0
            ink.tabs = kept.1
            ink.apply(animated: false)
        }
        // Over the painting at night, in the light look: the light clock, named by the root itself.
        ink.launch = false
        ink.tabs = TabsInk.style(paintingUnder: true, colorScheme: .light)
        ink.apply(animated: false)
        XCTAssertEqual(host.preferredStatusBarStyle, .lightContent)
        XCTAssertNil(host.childForStatusBarStyle, "a child answers for the status bar over the app's own ink")
        XCTAssertEqual(host.preferredStatusBarUpdateAnimation, .fade)
        // Off the painting (a cream page) in the light look: the dark clock.
        ink.tabs = TabsInk.style(paintingUnder: false, colorScheme: .light)
        ink.apply(animated: false)
        XCTAssertEqual(host.preferredStatusBarStyle, .darkContent)
        // The launch still, whatever the tabs say: light.
        ink.launch = true
        ink.apply(animated: false)
        XCTAssertEqual(host.preferredStatusBarStyle, .lightContent)
    }
}
