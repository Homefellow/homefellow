import XCTest

// Taps as a finger does, where XCTest's unit tests can't reach: hit-testing. Runs the preview household (no mailbox),
// opened on a place.
final class JoiningUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    /// "Someone else" on "Which one are you?", tapped in the middle of its dashed circle (where a finger lands, and
    /// where XCUITest taps), opens the name's box. Its circle is only a stroke: without a shape of its own the middle
    /// wasn't part of the button.
    func testSomeoneElseOpensTheNameBox() {
        let app = XCUIApplication()
        app.launchArguments = ["-HFPreview", "YES", "-HFPlace", "join-which"]
        app.launch()
        let someone = app.buttons["Someone else"]
        XCTAssertTrue(someone.waitForExistence(timeout: 60), app.debugDescription)
        // The circle's middle: 42 pt down a button whose circle is 84 pt across.
        someone.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 42 / someone.frame.height)).tap()
        XCTAssertTrue(app.textFields["Name"].waitForExistence(timeout: 10), app.debugDescription)
    }
}
