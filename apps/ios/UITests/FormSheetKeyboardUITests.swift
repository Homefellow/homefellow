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
        XCTAssertTrue(keyboard.waitForExistence(timeout: 5),
                      "New event must open with the software keyboard. Alerts: \(app.alerts.count), orientation: \(XCUIDevice.shared.orientation.rawValue)")

        // The form's last field, tapped low in the sheet with the keys down: when they come up it stands above them.
        // A docked keyboard can still be in the accessibility tree after it moves below
        // the window, especially after a rotation. Only tap a visible dismiss key.
        let hide = keyboard.buttons["Hide keyboard"].firstMatch
        if hide.isHittable { hide.tap() }
        // The window's middle is the sheet's, either way up.
        app.swipeUp(velocity: .slow)
        app.swipeUp(velocity: .slow)
        let place = app.textFields["Place"].firstMatch
        XCTAssertTrue(place.waitForExistence(timeout: 5), app.debugDescription)
        place.tap()
        XCTAssertTrue(keyboard.waitForExistence(timeout: 5), app.debugDescription)
        place.typeText("Riverside Clinic")
        sleep(1)
        XCTAssertTrue(keyboard.frame.intersects(app.frame), "The keyboard must actually be on screen")
        XCTAssertLessThanOrEqual(place.frame.maxY, keyboard.frame.minY, "the field typed into is behind the keyboard")
        XCTAssertTrue(add.isHittable, "Add is hidden")
        XCTAssertLessThanOrEqual(add.frame.maxY, keyboard.frame.minY, "Add is behind the keyboard")
    }

    func testTheFieldAndAddStayAboveTheKeyboardSideways() throws { try check(.landscapeLeft) }

    func testTheFieldAndAddStayAboveTheKeyboardUpright() throws { try check(.portrait) }
}
