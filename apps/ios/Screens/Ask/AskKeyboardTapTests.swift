import SwiftUI
import UIKit
import XCTest
@testable import Homefellow

// A tap in Ask's chat lowers the keyboard (AskKeyboardTap.swift): the recogniser goes on the scroll view the chat is
// in, never cancels or delays touches (so chips and long-presses still get theirs), and a tap ends the typing.
@MainActor
final class AskKeyboardTapTests: XCTestCase {
    private var window: UIWindow!

    override func setUp() {
        super.setUp()
        let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first
        window = scene.map { UIWindow(windowScene: $0) } ?? UIWindow(frame: UIScreen.main.bounds)
        window.frame = CGRect(x: 0, y: 0, width: 390, height: 844)
        window.rootViewController = UIViewController()
        window.makeKeyAndVisible()
    }

    override func tearDown() {
        window.isHidden = true
        window = nil
        super.tearDown()
    }

    func testTheTapGoesOnTheChatsScrollViewAndLeavesOtherTouchesAlone() {
        let scroll = UIScrollView(frame: window.bounds)
        let content = UIView(frame: CGRect(x: 0, y: 0, width: 390, height: 300))
        scroll.addSubview(content)
        var tapped = 0
        let finder = AskKeyboardTap.Finder { tapped += 1 }
        content.addSubview(finder)
        window.rootViewController!.view.addSubview(scroll)
        XCTAssertTrue(finder.scrollView === scroll, "on the scroll view itself, so the whole chat area takes it, empty space too")
        XCTAssertTrue(scroll.gestureRecognizers?.contains(finder.tap) == true)
        XCTAssertFalse(finder.tap.cancelsTouchesInView, "a chip or an answer still gets its touch")
        XCTAssertFalse(finder.tap.delaysTouchesBegan)
        XCTAssertFalse(finder.tap.delaysTouchesEnded)
        XCTAssertTrue(finder.gestureRecognizer(finder.tap, shouldRecognizeSimultaneouslyWith: UILongPressGestureRecognizer()), "long-presses still work")
        XCTAssertFalse(finder.isUserInteractionEnabled, "it takes no touches itself")
        finder.tapped()
        XCTAssertEqual(tapped, 1)
        // Once only, however often it moves.
        finder.removeFromSuperview()
        content.addSubview(finder)
        XCTAssertEqual(scroll.gestureRecognizers?.filter { $0 === finder.tap }.count, 1)
    }

    func testATapLowersTheKeyboard() {
        let field = UITextField(frame: CGRect(x: 0, y: 700, width: 300, height: 44))
        window.rootViewController!.view.addSubview(field)
        XCTAssertTrue(field.becomeFirstResponder())
        XCTAssertTrue(field.isFirstResponder)
        AskKeyboardTap.lowerKeyboard()
        XCTAssertFalse(field.isFirstResponder, "typing ends")
    }

    func testInTheChatTheFinderSitsInsideTheScrollView() throws {
        // As AskChatView places it: in the scroll view's content, a background.
        let host = UIHostingController(rootView: ScrollView { Text("Biscuit's vet is Paws & Claws.").background(AskKeyboardTap { }) })
        window.rootViewController = host
        host.view.frame = window.bounds
        host.view.layoutIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.2))
        func finders(_ v: UIView) -> [AskKeyboardTap.Finder] { (v as? AskKeyboardTap.Finder).map { [$0] } ?? v.subviews.flatMap(finders) }
        let found = try XCTUnwrap(finders(host.view).first, "the finder is in the view tree")
        XCTAssertNotNil(found.scrollView, "SwiftUI's ScrollView is a UIScrollView the recogniser goes on")
    }
}
