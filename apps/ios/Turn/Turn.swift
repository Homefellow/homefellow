import XCTest

// Turns the simulator, for the harness's shots of an iPad both ways (tools/harness/app.py, HOMEFELLOW_APP_TURNS). simctl
// has no way to turn a device and an iPad app can't turn itself, but a UI test can, and the device stays turned
// after it. Never part of the app's own tests: it has its own scheme, Turn.
final class Turn: XCTestCase {
    func testLandscape() {
        XCUIDevice.shared.orientation = .landscapeLeft
        sleep(2)
    }

    func testPortrait() {
        XCUIDevice.shared.orientation = .portrait
        sleep(2)
    }
}
