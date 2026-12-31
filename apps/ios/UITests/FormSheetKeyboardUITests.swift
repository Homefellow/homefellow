import XCTest

// An iPad's add form with the on-screen keyboard up, turned either way: the system's form sheet and the form's own
// keyboard avoidance keep the field being typed into and the Add button above the keys (no sizing of our own). Only on
// an iPad with the on-screen keyboard (a hardware keyboard shows none).
final class FormSheetKeyboardUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    override func tearDown() {
        if UIDevice.current.userInterfaceIdiom == .pad && XCUIDevice.shared.orientation != .portrait {
            XCUIDevice.shared.orientation = .portrait
        }
    }

    private func check(_ orientation: UIDeviceOrientation) throws {
        try XCTSkipIf(UIDevice.current.userInterfaceIdiom != .pad, "an iPad's form sheet")
        // A freshly booted iPad can delay rotation until after XCTest times out.
        // Launch Today and wait for its controls before turning the device.
        let app = XCUIApplication.interactiveToday(allApps: false)
        // Tear down the keyboard and sheet before tearDown restores portrait.
        defer { app.terminate() }
        let menu = app.buttons["Add"].firstMatch
        XCTAssertTrue(menu.existsOrWait(timeout: 60))
        app.turn(to: orientation)
        menu.waitForTapTarget(in: app)
        menu.tap()
        let newEvent = app.buttons["New event"].firstMatch
        XCTAssertTrue(newEvent.waitForExistence(timeout: 10))
        newEvent.tap()
        let add = app.buttons["Add to today"].firstMatch
        XCTAssertTrue(add.waitForExistence(timeout: 60), app.debugDescription)
        let keyboard = app.keyboards.firstMatch

        // The docked keyboard can remain in the tree below the window. The pinned
        // Add button follows the sheet as it resizes, even when Place is off screen.
        func waitForKeyboard(visible: Bool, line: UInt = #line) {
            var previous: CGRect?
            let settled = NSPredicate { _, _ in
                // Separate queries can span different layouts and each can take
                // several seconds on a busy runner. Sample both in one snapshot.
                guard let screen = try? app.snapshot(), !screen.frame.isEmpty else {
                    previous = nil
                    return false
                }
                var onScreen = false
                var frame: CGRect?
                func visit(_ item: XCUIElementSnapshot) {
                    if item.elementType == .keyboard && !item.frame.intersection(screen.frame).isEmpty {
                        onScreen = true
                    }
                    if item.elementType == .button && item.label == "Add to today" {
                        frame = item.frame
                    }
                    for child in item.children { visit(child) }
                }
                visit(screen)
                guard onScreen == visible, let frame, !frame.isEmpty else {
                    previous = nil
                    return false
                }
                defer { previous = frame }
                return frame == previous
            }
            let ready = XCTNSPredicateExpectation(predicate: settled, object: nil)
            XCTAssertEqual(XCTWaiter.wait(for: [ready], timeout: 15), .completed,
                           "Expected a settled form with keyboard visible: \(visible). "
                           + "Alerts: \(app.alerts.count), orientation: \(XCUIDevice.shared.orientation.rawValue)", line: line)
        }

        // Tap the last field with the keys down, then check it above the keys.
        XCTAssertTrue(keyboard.waitForExistence(timeout: 5),
                      "New event must open with the software keyboard. Alerts: \(app.alerts.count), orientation: \(XCUIDevice.shared.orientation.rawValue)")
        let hide = keyboard.buttons["Hide keyboard"].firstMatch
        if hide.isHittable {
            hide.tap()
            waitForKeyboard(visible: false)
        }
        let place = app.textFields["Place"].firstMatch
        for _ in 0..<2 {
            if place.exists && place.isHittable && place.frame.maxY <= add.frame.minY { break }
            app.swipeUp(velocity: .slow)
        }
        XCTAssertTrue(place.wait(for: \.isHittable, toEqual: true, timeout: 5))
        place.tap()
        // iPadOS can keep a zero-height keyboard until text input begins.
        XCTAssertTrue(keyboard.waitForExistence(timeout: 5), app.debugDescription)
        place.typeText("Riverside Clinic")
        waitForKeyboard(visible: true)
        XCTAssertTrue(keyboard.frame.intersects(app.frame), "The keyboard must actually be on screen")
        XCTAssertLessThanOrEqual(place.frame.maxY, keyboard.frame.minY, "the field typed into is behind the keyboard")
        XCTAssertTrue(add.isHittable, "Add is hidden")
        XCTAssertLessThanOrEqual(add.frame.maxY, keyboard.frame.minY, "Add is behind the keyboard")
    }

    func testTheFieldAndAddStayAboveTheKeyboardSideways() throws { try check(.landscapeLeft) }

    func testTheFieldAndAddStayAboveTheKeyboardUpright() throws { try check(.portrait) }
}
